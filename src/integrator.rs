use crate::{
    geometry::{EPSILON, Ray},
    material::Material,
    sampling::Sampler,
    scene::Scene,
};
use glam::{Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Beauty,
    Normals,
    Depth,
    Cost,
}

impl ViewMode {
    pub const ALL: [Self; 4] = [Self::Beauty, Self::Normals, Self::Depth, Self::Cost];
    pub fn name(self) -> &'static str {
        match self {
            Self::Beauty => "PATH TRACED",
            Self::Normals => "SURFACE NORMALS",
            Self::Depth => "CAMERA DEPTH",
            Self::Cost => "INTERSECTION COST",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "beauty" => Some(Self::Beauty),
            "normals" => Some(Self::Normals),
            "depth" => Some(Self::Depth),
            "cost" => Some(Self::Cost),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub bounces: u8,
    pub accelerated: bool,
    pub mode: ViewMode,
    pub exposure: f32,
    pub aperture: f32,
    pub focus: f32,
    pub seed: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            bounces: 8,
            accelerated: true,
            mode: ViewMode::Beauty,
            exposure: 0.0,
            aperture: 0.0,
            focus: 9.0,
            seed: 42,
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub rays: u64,
    pub primitive_tests: u64,
}

impl Stats {
    pub fn add(&mut self, other: Self) {
        self.rays += other.rays;
        self.primitive_tests += other.primitive_tests;
    }
}

pub fn trace(scene: &Scene, mut ray: Ray, settings: &Settings, rng: &mut Sampler) -> (Vec3, Stats) {
    let mut stats = Stats::default();
    let mut radiance = Vec3::ZERO;
    let mut throughput = Vec3::ONE;
    let mut absorption = Vec3::ZERO;
    let mut previous_pdf = 0.0;
    let mut previous_point = ray.origin;
    let mut previous_specular = true;

    for bounce in 0..=settings.bounces {
        let mut tests = 0;
        let intersection = scene.hit(ray, f32::INFINITY, settings.accelerated, &mut tests);
        stats.rays += 1;
        stats.primitive_tests += u64::from(tests);
        if settings.mode == ViewMode::Cost {
            let cost = (tests as f32 / 64.0).clamp(0.0, 1.0);
            return (vec3(cost, 0.12 + 0.65 * (1.0 - cost), 1.0 - cost), stats);
        }
        let Some((id, hit)) = intersection else {
            if settings.mode == ViewMode::Beauty {
                radiance += throughput * scene.environment(ray.direction);
            }
            break;
        };
        if settings.mode == ViewMode::Normals {
            return (hit.normal * 0.5 + 0.5, stats);
        }
        if settings.mode == ViewMode::Depth {
            return (Vec3::splat((-hit.distance / 12.0).exp()), stats);
        }

        throughput *= (-absorption * hit.distance).exp();
        let point = ray.at(hit.distance);
        let material = scene.materials[id];
        if let Material::Light(emission) = material {
            let weight = if previous_specular {
                1.0
            } else {
                power_heuristic(previous_pdf, scene.light_pdf(previous_point))
            };
            radiance += throughput * emission * weight;
            break;
        }
        if bounce == settings.bounces {
            break;
        }
        let entering = ray.direction.dot(hit.normal) < 0.0;
        let normal = if entering { hit.normal } else { -hit.normal };
        let outgoing = -ray.direction;

        if !matches!(material, Material::Glass { .. }) {
            let (direction, light_pdf) = scene.sample_light(point, rng);
            let (bsdf, bsdf_pdf) = material.evaluate(point, normal, outgoing, direction);
            let cosine = normal.dot(direction).max(0.0);
            if cosine > 0.0 && bsdf.max_element() > 0.0 {
                let shadow = spawn_ray(point, hit.normal, direction);
                let mut shadow_tests = 0;
                let blocker = scene.hit(
                    shadow,
                    f32::INFINITY,
                    settings.accelerated,
                    &mut shadow_tests,
                );
                stats.rays += 1;
                stats.primitive_tests += u64::from(shadow_tests);
                if let Some((light_id, _)) = blocker
                    && let Material::Light(emission) = scene.materials[light_id]
                {
                    let weight = power_heuristic(light_pdf, bsdf_pdf);
                    radiance += throughput * bsdf * emission * (cosine * weight / light_pdf);
                }
            }
        }

        let Some(scatter) = material.sample(point, normal, outgoing, entering, rng) else {
            break;
        };
        throughput *= scatter.weight;
        if scatter.transmitted
            && let Material::Glass {
                absorption: coefficient,
                ..
            } = material
        {
            // Built-in scenes contain separate, non-nested glass solids.
            absorption = if entering { coefficient } else { Vec3::ZERO };
        }
        previous_pdf = scatter.pdf;
        previous_point = point;
        previous_specular = scatter.specular;
        ray = spawn_ray(point, hit.normal, scatter.direction);
        if bounce >= 3 {
            let survival = throughput.max_element().clamp(0.1, 0.95);
            if rng.next() > survival {
                break;
            }
            throughput /= survival;
        }
    }
    (radiance, stats)
}

fn spawn_ray(point: Vec3, normal: Vec3, direction: Vec3) -> Ray {
    let side = if direction.dot(normal) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    Ray {
        origin: point + side * EPSILON * 3.0 * normal,
        direction: direction.normalize(),
    }
}

fn power_heuristic(a: f32, b: f32) -> f32 {
    // Ratio form avoids squaring large densities.
    if a <= 0.0 {
        return 0.0;
    }
    1.0 / (1.0 + (b / a).powi(2))
}

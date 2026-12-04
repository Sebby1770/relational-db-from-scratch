use crate::{
    bvh::Bvh,
    geometry::{Hit, Ray, Shape},
    material::Material,
    sampling::{Sampler, local_to_world},
};
use glam::{Vec3, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Gallery,
    Cornell,
    Lattice,
}

impl Preset {
    pub const ALL: [Self; 3] = [Self::Gallery, Self::Cornell, Self::Lattice];
    pub fn name(self) -> &'static str {
        match self {
            Self::Gallery => "GLASS ATELIER",
            Self::Cornell => "CORNELL CHAMBER",
            Self::Lattice => "ORBITAL LATTICE",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "gallery" => Some(Self::Gallery),
            "cornell" => Some(Self::Cornell),
            "lattice" => Some(Self::Lattice),
            _ => None,
        }
    }
}

pub struct Scene {
    pub preset: Preset,
    pub shapes: Vec<Shape>,
    pub materials: Vec<Material>,
    bvh: Bvh,
    light_id: usize,
}

impl Scene {
    pub fn new(preset: Preset) -> Self {
        let mut shapes = Vec::new();
        let mut materials = Vec::new();
        let mut add = |shape, material| {
            shapes.push(shape);
            materials.push(material);
        };
        let ivory = Material::Diffuse(vec3(0.72, 0.69, 0.61));
        let copper = Material::Metal {
            color: vec3(0.95, 0.58, 0.31),
            roughness: 0.2,
        };
        let silver = Material::Metal {
            color: vec3(0.92, 0.95, 0.98),
            roughness: 0.09,
        };
        let glass = Material::Glass {
            ior: 1.5,
            absorption: vec3(0.14, 0.018, 0.035),
        };
        match preset {
            Preset::Gallery => {
                add(Shape::Ground, Material::Tiles);
                add(
                    Shape::Ring {
                        center: vec3(-1.05, 1.95, -0.7),
                        inner: 1.05,
                        outer: 1.62,
                        half_depth: 0.28,
                    },
                    copper,
                );
                add(
                    Shape::Block {
                        min: vec3(-2.7, 0.0, -1.1),
                        max: vec3(0.6, 0.33, -0.25),
                    },
                    ivory,
                );
                add(
                    Shape::Block {
                        min: vec3(0.2, 0.0, 0.15),
                        max: vec3(2.25, 0.24, 2.1),
                    },
                    ivory,
                );
                add(
                    Shape::Sphere {
                        center: vec3(1.12, 1.14, 1.10),
                        radius: 0.9,
                    },
                    glass,
                );
                add(
                    Shape::Block {
                        min: vec3(0.9, 0.0, -1.7),
                        max: vec3(2.1, 1.5, -0.5),
                    },
                    Material::Diffuse(vec3(0.025, 0.21, 0.23)),
                );
                add(
                    Shape::Sphere {
                        center: vec3(1.5, 2.08, -1.1),
                        radius: 0.58,
                    },
                    silver,
                );
                add(
                    Shape::Sphere {
                        center: vec3(-1.5, 0.42, 1.25),
                        radius: 0.42,
                    },
                    Material::Diffuse(vec3(0.75, 0.06, 0.025)),
                );
                // A row of progressively rougher metals makes microfacet scattering visible.
                for i in 0..7 {
                    add(
                        Shape::Sphere {
                            center: vec3(-2.4 + i as f32 * 0.73, 0.18, 3.0),
                            radius: 0.18,
                        },
                        Material::Metal {
                            color: vec3(0.92, 0.71, 0.32),
                            roughness: 0.06 + i as f32 * 0.12,
                        },
                    );
                }
            }
            Preset::Cornell => {
                add(Shape::Ground, ivory);
                add(
                    Shape::Block {
                        min: vec3(-2.8, 0.0, -2.8),
                        max: vec3(2.8, 5.0, -2.7),
                    },
                    ivory,
                );
                add(
                    Shape::Block {
                        min: vec3(-2.8, 0.0, -2.7),
                        max: vec3(-2.7, 5.0, 2.7),
                    },
                    Material::Diffuse(vec3(0.68, 0.035, 0.025)),
                );
                add(
                    Shape::Block {
                        min: vec3(2.7, 0.0, -2.7),
                        max: vec3(2.8, 5.0, 2.7),
                    },
                    Material::Diffuse(vec3(0.025, 0.5, 0.16)),
                );
                add(
                    Shape::Block {
                        min: vec3(-2.8, 4.95, -2.8),
                        max: vec3(2.8, 5.05, 2.7),
                    },
                    ivory,
                );
                add(
                    Shape::Block {
                        min: vec3(-1.95, 0.0, -1.7),
                        max: vec3(-0.35, 2.3, -0.15),
                    },
                    ivory,
                );
                add(
                    Shape::Sphere {
                        center: vec3(1.05, 0.95, 0.85),
                        radius: 0.95,
                    },
                    glass,
                );
                add(
                    Shape::Sphere {
                        center: vec3(-1.15, 2.78, -0.92),
                        radius: 0.48,
                    },
                    copper,
                );
            }
            Preset::Lattice => {
                add(Shape::Ground, Material::Tiles);
                add(
                    Shape::Sphere {
                        center: vec3(0.0, 1.65, 0.0),
                        radius: 0.95,
                    },
                    glass,
                );
                // Three spherical orbits of individual polished beads.
                for orbit in 0..3 {
                    for i in 0..96 {
                        let angle = TAU * i as f32 / 96.0;
                        let radius = 1.7 + orbit as f32 * 0.38;
                        let (s, c) = angle.sin_cos();
                        let p = match orbit {
                            0 => vec3(radius * c, 1.65 + radius * s * 0.55, radius * s * 0.83),
                            1 => vec3(
                                radius * s * 0.75,
                                1.65 + radius * c * 0.67,
                                radius * c * 0.74,
                            ),
                            _ => vec3(
                                radius * c * 0.80,
                                1.65 + radius * s * 0.62,
                                radius * c * 0.60,
                            ),
                        };
                        let color = match orbit {
                            0 => vec3(0.94, 0.54, 0.22),
                            1 => vec3(0.20, 0.76, 0.89),
                            _ => vec3(0.85, 0.25, 0.42),
                        };
                        add(
                            Shape::Sphere {
                                center: p,
                                radius: 0.065,
                            },
                            Material::Metal {
                                color,
                                roughness: 0.16,
                            },
                        );
                    }
                }
                for x in -5..=5 {
                    for z in -5..=5 {
                        if x * x + z * z < 10 {
                            continue;
                        }
                        add(
                            Shape::Sphere {
                                center: vec3(x as f32 * 0.65, 0.12, z as f32 * 0.65),
                                radius: 0.12,
                            },
                            silver,
                        );
                    }
                }
            }
        }
        let (center, radius, power) = if preset == Preset::Cornell {
            (vec3(0.0, 4.35, -0.3), 0.52, vec3(20.0, 18.0, 15.0))
        } else {
            (vec3(-3.5, 6.0, 3.0), 1.2, vec3(16.0, 13.5, 10.0))
        };
        let light_id = shapes.len();
        shapes.push(Shape::Sphere { center, radius });
        materials.push(Material::Light(power));
        let bvh = Bvh::new(&shapes);
        Self {
            preset,
            shapes,
            materials,
            bvh,
            light_id,
        }
    }

    pub fn move_light(&mut self, angle: f32) {
        if let Shape::Sphere { ref mut center, .. } = self.shapes[self.light_id] {
            *center = if self.preset == Preset::Cornell {
                vec3(angle.cos() * 1.5, 4.35, angle.sin() * 1.3)
            } else {
                vec3(angle.cos() * 4.6, 6.0, angle.sin() * 4.6)
            };
        }
        self.bvh = Bvh::new(&self.shapes);
    }

    pub fn hit(
        &self,
        ray: Ray,
        limit: f32,
        accelerated: bool,
        tests: &mut u32,
    ) -> Option<(usize, Hit)> {
        self.bvh.hit(&self.shapes, ray, limit, accelerated, tests)
    }

    pub fn environment(&self, direction: Vec3) -> Vec3 {
        if self.preset == Preset::Cornell {
            return Vec3::ZERO;
        }
        let sky = vec3(0.10, 0.14, 0.23).lerp(vec3(0.28, 0.47, 0.67), direction.y.clamp(0.0, 1.0));
        sky * 0.65
    }

    /// Uniform solid-angle sampling of the visible cone of the spherical emitter.
    pub fn sample_light(&self, point: Vec3, rng: &mut Sampler) -> (Vec3, f32) {
        let Shape::Sphere { center, radius } = self.shapes[self.light_id] else {
            unreachable!()
        };
        let offset = center - point;
        let distance_sq = offset.length_squared();
        let one_minus_cos = cone_width(radius * radius / distance_sq);
        let cosine = 1.0 - rng.next() * one_minus_cos;
        let sine = (1.0 - cosine * cosine).max(0.0).sqrt();
        let phi = TAU * rng.next();
        let direction = local_to_world(
            vec3(sine * phi.cos(), sine * phi.sin(), cosine),
            offset.normalize(),
        );
        (direction, 1.0 / (2.0 * PI * one_minus_cos))
    }

    pub fn light_pdf(&self, point: Vec3) -> f32 {
        let Shape::Sphere { center, radius } = self.shapes[self.light_id] else {
            unreachable!()
        };
        1.0 / (2.0 * PI * cone_width(radius * radius / (center - point).length_squared()))
    }
}

/// Stable form of 1 - sqrt(1 - r²/d²), avoiding cancellation for distant lights.
fn cone_width(ratio: f32) -> f32 {
    let ratio = ratio.clamp(1e-12, 1.0);
    ratio / (1.0 + (1.0 - ratio).sqrt())
}

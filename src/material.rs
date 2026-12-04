use crate::sampling::{Sampler, local_to_world};
use glam::{Vec3, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy)]
pub enum Material {
    Diffuse(Vec3),
    Metal { color: Vec3, roughness: f32 },
    Glass { ior: f32, absorption: Vec3 },
    Light(Vec3),
    Tiles,
}

pub struct Scatter {
    pub direction: Vec3,
    /// BSDF * cosine / PDF for finite lobes; Fresnel probabilities cancel for glass.
    pub weight: Vec3,
    pub pdf: f32,
    pub specular: bool,
    pub transmitted: bool,
}

impl Material {
    pub fn name(self) -> &'static str {
        match self {
            Self::Diffuse(_) => "DIFFUSE",
            Self::Metal { .. } => "GGX METAL",
            Self::Glass { .. } => "DIELECTRIC",
            Self::Light(_) => "EMITTER",
            Self::Tiles => "TILED FLOOR",
        }
    }

    pub fn albedo(self, point: Vec3) -> Vec3 {
        match self {
            Self::Diffuse(color) | Self::Metal { color, .. } | Self::Light(color) => color,
            Self::Glass { absorption, .. } => (-absorption).exp(),
            Self::Tiles => {
                let tile = point.xz() / 1.5;
                let local = tile - tile.floor();
                let seam = local.min(1.0 - local).min_element() < 0.008;
                let checker = (tile.x.floor() + tile.y.floor()).rem_euclid(2.0);
                vec3(0.16, 0.20, 0.24) * if seam { 0.35 } else { 0.75 + 0.25 * checker }
            }
        }
    }

    /// Evaluate a finite reflection lobe and its sampling density.
    pub fn evaluate(
        self,
        point: Vec3,
        normal: Vec3,
        outgoing: Vec3,
        incoming: Vec3,
    ) -> (Vec3, f32) {
        let no_v = normal.dot(outgoing).max(0.0);
        let no_l = normal.dot(incoming).max(0.0);
        if no_v <= 0.0 || no_l <= 0.0 {
            return (Vec3::ZERO, 0.0);
        }
        match self {
            Self::Diffuse(_) | Self::Tiles => (self.albedo(point) / PI, no_l / PI),
            Self::Metal { color, roughness } => {
                let half = (outgoing + incoming).normalize_or_zero();
                let no_h = normal.dot(half).max(0.0);
                let vo_h = outgoing.dot(half).max(1e-7);
                let alpha = roughness.clamp(0.035, 1.0).powi(2);
                let denominator = no_h * no_h * (alpha * alpha - 1.0) + 1.0;
                let distribution = alpha * alpha / (PI * denominator * denominator);
                let geometry = smith(no_v, alpha) * smith(no_l, alpha);
                let fresnel = color + (Vec3::ONE - color) * (1.0 - vo_h).powi(5);
                (
                    fresnel * (distribution * geometry / (4.0 * no_v * no_l)),
                    distribution * no_h / (4.0 * vo_h),
                )
            }
            _ => (Vec3::ZERO, 0.0),
        }
    }

    pub fn sample(
        self,
        point: Vec3,
        normal: Vec3,
        outgoing: Vec3,
        entering: bool,
        rng: &mut Sampler,
    ) -> Option<Scatter> {
        let direction = match self {
            Self::Glass { ior, .. } => {
                let eta = if entering { 1.0 / ior } else { ior };
                let incident = -outgoing;
                let cosine = normal.dot(outgoing).clamp(0.0, 1.0);
                let refracted = refract(incident, normal, eta);
                let reflect = refracted.is_none() || rng.next() < fresnel_dielectric(cosine, eta);
                // eta squared is the radiance-transport change across an interface.
                // It cancels when a path enters and later exits the same solid.
                return Some(Scatter {
                    direction: if reflect {
                        incident.reflect(normal)
                    } else {
                        refracted?
                    },
                    weight: Vec3::splat(if reflect { 1.0 } else { eta * eta }),
                    pdf: 0.0,
                    specular: true,
                    transmitted: !reflect,
                });
            }
            Self::Diffuse(_) | Self::Tiles => rng.cosine(normal),
            Self::Metal { roughness, .. } => {
                let alpha = roughness.clamp(0.035, 1.0).powi(2);
                let u = rng.next();
                let cosine = ((1.0 - u) / (1.0 + (alpha * alpha - 1.0) * u)).sqrt();
                let sine = (1.0 - cosine * cosine).max(0.0).sqrt();
                let phi = TAU * rng.next();
                let half = local_to_world(vec3(sine * phi.cos(), sine * phi.sin(), cosine), normal);
                if outgoing.dot(half) <= 0.0 {
                    return None;
                }
                (-outgoing).reflect(half)
            }
            Self::Light(_) => return None,
        };
        let (bsdf, pdf) = self.evaluate(point, normal, outgoing, direction);
        if pdf <= 0.0 {
            return None;
        }
        Some(Scatter {
            direction,
            weight: bsdf * normal.dot(direction).max(0.0) / pdf,
            pdf,
            specular: false,
            transmitted: false,
        })
    }
}

use glam::Vec3Swizzles;

fn smith(cosine: f32, alpha: f32) -> f32 {
    2.0 * cosine / (cosine + (alpha * alpha + (1.0 - alpha * alpha) * cosine * cosine).sqrt())
}

/// Exact unpolarized dielectric Fresnel reflectance, with eta = incident / transmitted IOR.
fn fresnel_dielectric(cosine: f32, eta: f32) -> f32 {
    let sin_squared = eta * eta * (1.0 - cosine * cosine);
    if sin_squared >= 1.0 {
        return 1.0;
    }
    let transmitted_cosine = (1.0 - sin_squared).sqrt();
    let parallel = (cosine - eta * transmitted_cosine) / (cosine + eta * transmitted_cosine);
    let perpendicular = (eta * cosine - transmitted_cosine) / (eta * cosine + transmitted_cosine);
    0.5 * (parallel * parallel + perpendicular * perpendicular)
}

fn refract(incident: Vec3, normal: Vec3, eta: f32) -> Option<Vec3> {
    let cosine = (-incident).dot(normal).clamp(0.0, 1.0);
    let perpendicular = eta * (incident + cosine * normal);
    let parallel_sq = 1.0 - perpendicular.length_squared();
    (parallel_sq >= 0.0).then(|| (perpendicular - parallel_sq.sqrt() * normal).normalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snell_and_total_internal_reflection() {
        assert!((fresnel_dielectric(1.0, 1.0 / 1.5) - 0.04).abs() < 1e-6);
        assert_eq!(refract(-Vec3::Y, Vec3::Y, 1.0 / 1.5).unwrap(), -Vec3::Y);
        let grazing = vec3(0.9, -0.43589, 0.0).normalize();
        assert!(refract(grazing, Vec3::Y, 1.5).is_none());
        assert_eq!(fresnel_dielectric(0.43589, 1.5), 1.0);
    }
    #[test]
    fn lambertian_sample_cancels_its_pdf() {
        let color = vec3(0.4, 0.6, 0.8);
        let mut rng = Sampler::new(1, 0, 0);
        for _ in 0..100 {
            let sample = Material::Diffuse(color)
                .sample(Vec3::ZERO, Vec3::Y, Vec3::Y, true, &mut rng)
                .unwrap();
            assert!((sample.weight - color).length() < 1e-5);
        }
    }
}

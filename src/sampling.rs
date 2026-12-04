use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// A stream per pixel and sample makes images independent of thread scheduling.
pub struct Sampler(u64);

impl Sampler {
    pub fn new(pixel: u64, sample: u32, seed: u64) -> Self {
        Self(
            seed ^ pixel.wrapping_mul(0x9e3779b97f4a7c15)
                ^ u64::from(sample).wrapping_mul(0xd1b54a32d192ed03),
        )
    }

    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
        value ^= value >> 31;
        (value >> 40) as f32 * (1.0 / 16777216.0)
    }

    pub fn disk(&mut self) -> Vec2 {
        let radius = self.next().sqrt();
        let angle = TAU * self.next();
        radius * Vec2::new(angle.cos(), angle.sin())
    }

    pub fn cosine(&mut self, normal: Vec3) -> Vec3 {
        let disk = self.disk();
        local_to_world(
            disk.extend((1.0 - disk.length_squared()).max(0.0).sqrt()),
            normal,
        )
    }
}

pub fn local_to_world(local: Vec3, normal: Vec3) -> Vec3 {
    let axis = if normal.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let tangent = axis.cross(normal).normalize();
    tangent * local.x + normal.cross(tangent) * local.y + normal * local.z
}

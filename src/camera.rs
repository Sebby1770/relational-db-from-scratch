use crate::{geometry::Ray, scene::Preset};
use glam::{Vec2, Vec3, vec3};

#[derive(Clone, Copy)]
pub struct Camera {
    yaw: f32,
    elevation: f32,
    radius: f32,
    target: Vec3,
}

impl Default for Camera {
    fn default() -> Self {
        Self::for_scene(Preset::Gallery)
    }
}

impl Camera {
    pub fn for_scene(preset: Preset) -> Self {
        match preset {
            Preset::Gallery => Self {
                yaw: 0.22,
                elevation: 0.20,
                radius: 11.8,
                target: vec3(0.0, 1.45, 0.4),
            },
            Preset::Cornell => Self {
                yaw: 0.0,
                elevation: 0.02,
                radius: 12.5,
                target: vec3(0.0, 2.45, 0.0),
            },
            Preset::Lattice => Self {
                yaw: 0.3,
                elevation: 0.23,
                radius: 11.5,
                target: vec3(0.0, 1.5, 0.0),
            },
        }
    }

    pub fn orbit(&mut self, yaw: f32, elevation: f32) {
        self.yaw += yaw;
        self.elevation = (self.elevation + elevation).clamp(0.015, 1.38);
    }

    pub fn zoom(&mut self, steps: f32) {
        self.radius = (self.radius * (-steps * 0.10).exp()).clamp(5.2, 20.0);
    }

    pub fn view(self, width: usize, height: usize) -> View {
        let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
        let (sin_el, cos_el) = self.elevation.sin_cos();
        let back = vec3(sin_yaw * cos_el, sin_el, cos_yaw * cos_el);
        let right = vec3(cos_yaw, 0.0, -sin_yaw);
        let up = back.cross(right);
        let pixel = 2.0 * (18.0_f32.to_radians()).tan() / height as f32;
        View {
            origin: self.target + self.radius * back,
            forward: -back,
            right,
            up,
            top_left: -back + pixel * (up * height as f32 - right * width as f32) * 0.5,
            dx: right * pixel,
            dy: -up * pixel,
        }
    }
}

pub struct View {
    pub origin: Vec3,
    pub forward: Vec3,
    right: Vec3,
    up: Vec3,
    top_left: Vec3,
    dx: Vec3,
    dy: Vec3,
}

impl View {
    pub fn ray(&self, x: f32, y: f32, lens: Vec2, focus: f32) -> Ray {
        let direction = (self.top_left + x * self.dx + y * self.dy).normalize();
        let focal_point = self.origin + direction * (focus / direction.dot(self.forward));
        let origin = self.origin + lens.x * self.right + lens.y * self.up;
        Ray {
            origin,
            direction: (focal_point - origin).normalize(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lens_rays_meet_on_the_focal_plane() {
        let view = Camera::default().view(100, 100);
        let a = view.ray(40.0, 60.0, Vec2::ZERO, 9.0);
        let b = view.ray(40.0, 60.0, Vec2::new(0.1, -0.1), 9.0);
        let pa = a.at(9.0 / a.direction.dot(view.forward));
        let pb = b.at(9.0 / b.direction.dot(view.forward));
        assert!((pa - pb).length() < 1e-5);
    }
}

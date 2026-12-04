use crate::{
    camera::Camera,
    integrator::{Settings, Stats, ViewMode, trace},
    sampling::Sampler,
    scene::Scene,
};
use glam::Vec3;
use rayon::prelude::*;

pub const SAMPLE_LIMIT: u32 = 1024;

pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
    sum: Vec<Vec3>,
    pub samples: u32,
    pub stats: Stats,
}

impl Frame {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width * height],
            sum: vec![Vec3::ZERO; width * height],
            samples: 0,
            stats: Stats::default(),
        }
    }

    pub fn restart(&mut self) {
        self.samples = 0;
        self.stats = Stats::default();
    }

    pub fn sample(&mut self, scene: &Scene, camera: Camera, settings: &Settings) {
        let pass = self.samples;
        let view = camera.view(self.width, self.height);
        let width = self.width;
        let stats = self
            .sum
            .par_chunks_mut(width)
            .enumerate()
            .map(|(y, row)| {
                let mut row_stats = Stats::default();
                for (x, sum) in row.iter_mut().enumerate() {
                    let mut rng = Sampler::new((y * width + x) as u64, pass, settings.seed);
                    let (px, py) = (x as f32 + rng.next(), y as f32 + rng.next());
                    let lens = rng.disk() * settings.aperture;
                    let ray = view.ray(px, py, lens, settings.focus);
                    let (sample, stats) = trace(scene, ray, settings, &mut rng);
                    *sum = if pass == 0 { sample } else { *sum + sample };
                    row_stats.add(stats);
                }
                row_stats
            })
            .reduce(Stats::default, |mut a, b| {
                a.add(b);
                a
            });
        self.stats.add(stats);
        self.samples += 1;
        self.develop(settings);
    }

    /// Exposure is applied after accumulation, so changing it preserves samples.
    pub fn develop(&mut self, settings: &Settings) {
        let count = self.samples.max(1) as f32;
        self.pixels
            .par_iter_mut()
            .zip(&self.sum)
            .for_each(|(pixel, sum)| {
                let color = *sum / count;
                *pixel = if settings.mode == ViewMode::Beauty {
                    pack(tone_map(color * settings.exposure.exp2()))
                } else {
                    pack(color)
                };
            });
    }
}

fn tone_map(linear: Vec3) -> Vec3 {
    let mapped = (linear * (2.51 * linear + 0.03) / (linear * (2.43 * linear + 0.59) + 0.14))
        .clamp(Vec3::ZERO, Vec3::ONE);
    fn srgb(v: f32) -> f32 {
        if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    }
    Vec3::new(srgb(mapped.x), srgb(mapped.y), srgb(mapped.z))
}

fn pack(color: Vec3) -> u32 {
    let bytes = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0 + 0.5).as_uvec3();
    (bytes.x << 16) | (bytes.y << 8) | bytes.z
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Preset;

    #[test]
    fn deterministic_render_and_accumulation_reset() {
        let scene = Scene::new(Preset::Gallery);
        let settings = Settings::default();
        let camera = Camera::default();
        let mut frame = Frame::new(40, 30);
        frame.sample(&scene, camera, &settings);
        let first = frame.pixels.clone();
        frame.sample(&scene, camera, &settings);
        assert_ne!(first, frame.pixels);
        frame.restart();
        frame.sample(&scene, camera, &settings);
        assert_eq!(first, frame.pixels);
        let slow = Settings {
            accelerated: false,
            ..settings
        };
        frame.restart();
        frame.sample(&scene, camera, &slow);
        assert_eq!(first, frame.pixels);
    }

    #[test]
    fn indirect_light_changes_cornell_and_all_scenes_stay_finite() {
        for preset in Preset::ALL {
            let scene = Scene::new(preset);
            let camera = Camera::for_scene(preset);
            let mut frame = Frame::new(40, 30);
            let settings = Settings::default();
            for _ in 0..8 {
                frame.sample(&scene, camera, &settings);
            }
            assert!(
                frame
                    .sum
                    .iter()
                    .all(|value| value.is_finite() && value.min_element() >= 0.0)
            );
            assert!(frame.sum.iter().any(|value| value.max_element() > 0.1));
            if preset == Preset::Cornell {
                let indirect: f32 = frame.sum.iter().map(|value| value.element_sum()).sum();
                let one_bounce = Settings {
                    bounces: 1,
                    ..settings
                };
                frame.restart();
                for _ in 0..8 {
                    frame.sample(&scene, camera, &one_bounce);
                }
                let direct: f32 = frame.sum.iter().map(|value| value.element_sum()).sum();
                assert!(indirect > direct);
            }
        }
    }

    #[test]
    fn exposure_does_not_discard_samples() {
        let mut frame = Frame::new(30, 20);
        let mut settings = Settings::default();
        frame.sample(&Scene::new(Preset::Gallery), Camera::default(), &settings);
        let original = frame.pixels.clone();
        settings.exposure = 1.0;
        frame.develop(&settings);
        assert_ne!(original, frame.pixels);
        assert_eq!(frame.samples, 1);
    }
}

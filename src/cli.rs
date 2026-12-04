use crate::{
    integrator::{Settings, ViewMode},
    scene::Preset,
};
use std::{ffi::OsString, path::PathBuf};

pub const HELP: &str = "MERIDIAN / LIGHT TRANSPORT LAB

cargo run --release
cargo run --release -- --render meridian.png --scene gallery --samples 256
cargo run --release -- --benchmark --scene lattice --width 480 --height 300 --samples 16

Options
  --render FILE         Export a PNG without a display (overwrites FILE)
  --scene NAME          gallery | cornell | lattice
  --samples N           Samples per pixel, 1..4096 (default 128 for export)
  --width N --height N  Output dimensions, each 16..4096 (default 1200 x 750)
  --bounces N           Maximum scattering events, 1..24 (default 8)
  --exposure EV         Exposure in stops, -6..6 (default 0)
  --aperture N          Lens radius in world units, 0..0.3 (default 0)
  --focus N             Focal plane distance, 0.1..40 (default 9)
  --seed N              Reproducible random seed (default 42)
  --mode NAME           beauty | normals | depth | cost
  --no-bvh              Traverse every primitive for comparison
  --benchmark           Report rendering time and ray statistics without a window
  --help                Print this help

Viewer
  Drag / arrows         Orbit
  Scroll / W / S        Zoom
  Right click           Inspect surface and set focus
  Space                 Animate light
  Tab                   Next scene
  V                     Next diagnostic view
  B                     Toggle BVH
  [ / ]                 Decrease / increase bounce limit
  D                     Cycle lens aperture
  - / =                 Exposure down / up
  1 / 2 / 3             Render quality
  C                     Next experiment
  P                     Save current render as a timestamped PNG
  R                     Reset current scene
  Esc                   Close";

pub struct Options {
    pub output: Option<PathBuf>,
    pub preset: Preset,
    pub samples: u32,
    pub width: usize,
    pub height: usize,
    pub settings: Settings,
    pub benchmark: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            output: None,
            preset: Preset::Gallery,
            samples: 128,
            width: 1200,
            height: 750,
            settings: Settings::default(),
            benchmark: false,
        }
    }
}

impl Options {
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Option<Self>, String> {
        let mut args = args.into_iter();
        let mut options = Self::default();
        while let Some(flag) = args.next() {
            let flag = flag.to_str().ok_or("Option name is not valid UTF-8")?;
            match flag {
                "--help" | "-h" => return Ok(None),
                "--no-bvh" => {
                    options.settings.accelerated = false;
                    continue;
                }
                "--benchmark" => {
                    options.benchmark = true;
                    continue;
                }
                _ => {}
            }
            let value = args
                .next()
                .ok_or_else(|| format!("Missing value for {flag}. Use --help."))?;
            if flag == "--render" {
                if value.is_empty() {
                    return Err("Output filename is empty".into());
                }
                options.output = Some(value.into());
                continue;
            }
            let value = value.to_str().ok_or("Option value is not valid UTF-8")?;
            let number = || {
                value
                    .parse::<f32>()
                    .map_err(|_| format!("Invalid number for {flag}"))
            };
            match flag {
                "--scene" => {
                    options.preset =
                        Preset::parse(value).ok_or("Scene must be gallery, cornell or lattice")?
                }
                "--mode" => {
                    options.settings.mode = ViewMode::parse(value)
                        .ok_or("Mode must be beauty, normals, depth or cost")?
                }
                "--width" => options.width = integer(value, 16, 4096, flag)? as usize,
                "--height" => options.height = integer(value, 16, 4096, flag)? as usize,
                "--samples" => options.samples = integer(value, 1, 4096, flag)?,
                "--bounces" => options.settings.bounces = integer(value, 1, 24, flag)? as u8,
                "--seed" => {
                    options.settings.seed = value
                        .parse()
                        .map_err(|_| "Seed must be an unsigned integer")?
                }
                "--exposure" => options.settings.exposure = bounded(number()?, -6.0, 6.0, flag)?,
                "--aperture" => options.settings.aperture = bounded(number()?, 0.0, 0.3, flag)?,
                "--focus" => options.settings.focus = bounded(number()?, 0.1, 40.0, flag)?,
                _ => return Err(format!("Unknown option {flag}. Use --help.")),
            }
        }
        Ok(Some(options))
    }
}

fn integer(value: &str, min: u32, max: u32, flag: &str) -> Result<u32, String> {
    let number = value
        .parse::<u32>()
        .map_err(|_| format!("{flag} requires an integer from {min} to {max}"))?;
    if !(min..=max).contains(&number) {
        return Err(format!("{flag} must be between {min} and {max}"));
    }
    Ok(number)
}

fn bounded(value: f32, min: f32, max: f32, flag: &str) -> Result<f32, String> {
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err(format!(
            "{flag} must be a finite number between {min} and {max}"
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Option<Options>, String> {
        Options::parse(args.iter().map(OsString::from))
    }
    #[test]
    fn rejects_invalid_dimensions_and_nonfinite_settings() {
        for args in [
            vec!["--width", "0"],
            vec!["--height", "999999999"],
            vec!["--samples", "-1"],
            vec!["--bounces", "25"],
            vec!["--exposure", "NaN"],
            vec!["--aperture", "inf"],
            vec!["--focus", "0"],
            vec!["--scene", "unknown"],
            vec!["--width"],
        ] {
            assert!(parse(&args).is_err(), "{args:?}");
        }
        let options = parse(&["--render", "test.png", "--scene", "cornell", "--no-bvh"])
            .unwrap()
            .unwrap();
        assert_eq!(options.preset, Preset::Cornell);
        assert!(!options.settings.accelerated);
        assert!(parse(&["--help"]).unwrap().is_none());
    }
}

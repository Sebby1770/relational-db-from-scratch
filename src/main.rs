mod bvh;
mod camera;
mod cli;
mod geometry;
mod integrator;
mod material;
mod render;
mod sampling;
mod scene;
mod viewer;

use camera::Camera;
use render::Frame;
use scene::Scene;
use std::{error::Error, fs::File, io::BufWriter, path::Path, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let Some(options) = cli::Options::parse(std::env::args_os().skip(1))? else {
        println!("{}", cli::HELP);
        return Ok(());
    };
    if options.output.is_none() && !options.benchmark {
        return viewer::run(options);
    }
    let scene = Scene::new(options.preset);
    let camera = Camera::for_scene(options.preset);
    let mut frame = Frame::new(options.width, options.height);
    let started = Instant::now();
    for _ in 0..options.samples {
        frame.sample(&scene, camera, &options.settings);
    }
    let elapsed = started.elapsed().as_secs_f64();
    println!(
        "{} | {} objects | {} x {} | {} samples | {:.2}s | {:.2} Mrays/s | {:.1} primitive tests/ray",
        options.preset.name(),
        scene.shapes.len(),
        frame.width,
        frame.height,
        frame.samples,
        elapsed,
        frame.stats.rays as f64 / elapsed / 1e6,
        frame.stats.primitive_tests as f64 / frame.stats.rays.max(1) as f64
    );
    if let Some(path) = options.output {
        write_png(&frame, &path)?;
        println!("Saved {}", path.display());
    }
    Ok(())
}

fn write_png(frame: &Frame, path: &Path) -> Result<(), Box<dyn Error>> {
    let output = BufWriter::new(File::create(path)?);
    let mut encoder = png::Encoder::new(output, frame.width as u32, frame.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let mut rgb = Vec::with_capacity(frame.pixels.len() * 3);
    for pixel in &frame.pixels {
        rgb.extend_from_slice(&pixel.to_be_bytes()[1..]);
    }
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(())
}

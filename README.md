# Meridian · Light Transport Lab

An interactive Rust renderer for exploring how light forms an image. Follow reflections around a copper ring, look through absorbing glass, watch a red wall tint a pale surface, and measure how a spatial hierarchy accelerates hundreds of objects.

![Meridian's native control panel with the glass atelier scene](docs/lab.png)

## Run

Install a stable Rust toolchain, then run from the project directory.

```sh
cargo run --release
```

The viewer opens a native window with clickable controls and four guided experiments. Drag to orbit, scroll to zoom, and right-click a surface to inspect its material and focus the camera. Use a window at least 700 × 760. macOS and Windows use native windows. Linux needs X11 or XWayland and the `pkg-config` and `libx11-dev` packages on Debian/Ubuntu.

The CPU renderer updates interactively at reduced resolution. A stationary image accumulates up to 1,024 samples per pixel. Complex glass and glossy paths take longer to converge. Actual frame times depend on hardware, scene, bounce count and resolution. The on-screen statistics report measured milliseconds per sampling pass and primitive tests per ray.

## Explore

| Scene | What to investigate |
| --- | --- |
| Glass Atelier | Refraction, Fresnel reflection, absorption and a seven-sphere metal roughness progression |
| Cornell Chamber | Indirect lighting and red/green color bleeding from the walls |
| Orbital Lattice | Three orbits of metallic beads around glass, with 383 objects for acceleration experiments |

| Control | Action |
| --- | --- |
| Drag / arrow keys | Orbit |
| Scroll / W / S | Zoom |
| Right-click | Inspect a material and set the focal plane |
| Space | Animate or pause the area light |
| Tab | Next scene |
| V | Cycle beauty, normals, depth and intersection-cost views |
| B | Toggle BVH acceleration |
| [ / ] | Decrease / increase scattering events, up to 24 |
| D | Cycle pinhole, small aperture and large aperture |
| - / = | Adjust exposure without discarding accumulated samples |
| 1 / 2 / 3 | Limit the longest render dimension to 480 / 720 / 1200 |
| C | Load the next guided experiment |
| P | Export the current render to a timestamped PNG in the current directory |
| R | Reset the current scene's camera and light |
| Esc | Exit |

## Render and benchmark

Export the default scene without opening a window. Existing output files are overwritten.

```sh
cargo run --release -- --render meridian.png
cargo run --release -- --render cornell.png --scene cornell --samples 512
cargo run --release -- --render glass.png --aperture 0.1 --focus 10 --samples 512
```

Compare accelerated and brute-force traversal with identical settings and random seeds.

```sh
cargo run --release -- --benchmark --scene lattice --width 480 --height 300 --samples 16
cargo run --release -- --benchmark --scene lattice --width 480 --height 300 --samples 16 --no-bvh
```

Both commands report time, traced rays per second and primitive tests per ray. Use `--mode cost` to visualize primary-ray intersection work. Blue indicates few primitive tests and red indicates 64 or more. The counter excludes bounding-box tests. See `--help` for output dimensions, sampling, bounce, exposure, lens, view and seed options.

## How it works

- **Monte Carlo path tracing** follows sampled paths through diffuse, reflective and transmissive interactions. Russian roulette terminates low-contribution paths with compensating weights.
- **Multiple importance sampling** combines direct sampling of the spherical area light with material sampling, reducing noise without counting the same light twice.
- **Glass** uses Snell's law, exact unpolarized dielectric Fresnel reflection, total internal reflection and Beer–Lambert absorption.
- **Rough metals** use a GGX microfacet distribution, Smith masking/shadowing and a Schlick conductor approximation.
- **Thin-lens optics** sample points across the aperture and converge rays on the focal plane.
- **A bounding volume hierarchy** splits finite geometry along its longest extent, visits nearer children first and skips bounds beyond the nearest hit. The infinite ground is handled separately.
- **Deterministic parallel rendering** gives each pixel/sample its own random stream. Rayon distributes rows across CPU threads. Accumulation stays linear until exposure, tone mapping and sRGB encoding.

The scene primitives are analytic spheres, boxes and hollow cylinders. Glass solids in the built-in scenes are separate and non-nested. Direct-light visibility treats intervening glass as occluding. Refractive caustics are reached by material-sampled paths and can remain noisy. The renderer uses a finite bounce limit and single-scattering GGX, with no denoiser or participating media.

## Challenge yourself

Start with the on-screen experiments, then work through [the investigation guide](docs/EXPERIMENTS.md). It includes predictions to test, equations to derive and implementation challenges.

| Source | Responsibility |
| --- | --- |
| [geometry.rs](src/geometry.rs), [bvh.rs](src/bvh.rs) | Intersections, bounds and accelerated traversal |
| [material.rs](src/material.rs), [integrator.rs](src/integrator.rs) | Scattering, light sampling and path transport |
| [sampling.rs](src/sampling.rs), [render.rs](src/render.rs) | Reproducible samples, accumulation and display conversion |
| [camera.rs](src/camera.rs) | Orbit camera and thin lens |
| [scene.rs](src/scene.rs) | Scene presets and area-light sampling |
| [viewer.rs](src/viewer.rs), [cli.rs](src/cli.rs) | Native controls, experiments and headless entry points |

## Verification

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Tests cover intersection edge cases, BVH agreement with brute-force traversal over 2,000 random rays, Snell's law and total internal reflection, focal-plane convergence, deterministic accumulation, finite radiance, indirect lighting, controls and CLI validation. CI renders all three scenes without a display.

The original SQL database implementation is available at [the final database revision](https://github.com/Sebby1770/relational-db-from-scratch/tree/9d1fd07bddc4db9568d775ebfd50b48c07c54383).

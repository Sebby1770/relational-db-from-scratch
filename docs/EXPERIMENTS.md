# Investigations in light transport

Make a prediction before changing a control. Compare stationary images after the same sample count. Keep the seed, camera, resolution and exposure fixed when comparing algorithms.

## Why does glass have a reflective rim?

Open Glass Atelier. Orbit the large sphere and compare its center with its edge. Increase the bounce limit enough to include both entry and exit interfaces.

For an air-to-glass interface with refractive index 1.5, derive the normal-incidence reflectance.

```text
R(0) = ((n1 - n2) / (n1 + n2))² = 0.04
```

Explain why reflection approaches one at grazing incidence. Then derive the glass-to-air critical angle using Snell's law. It is about 41.8 degrees for index 1.5. Read the Fresnel and refraction functions in `src/material.rs` and explain each term.

A harder question is why a transmitted radiance path multiplies its weight by eta squared at an interface, and why that factor cancels across a complete trip into and out of the same solid.

## Where does the red on the white box come from?

Load Cornell Chamber. Compare one scattering event with eight, using fixed exposure. Look at the box beside the red wall and the shadows beneath the objects.

Draw a path from the camera to the pale box, to the red wall and finally to the light. Which bounce limit first permits that path? Distinguish the visible material color from the color of incoming illumination.

Export two reproducible images.

```sh
cargo run --release -- --render direct.png --scene cornell --bounces 1 --samples 512
cargo run --release -- --render indirect.png --scene cornell --bounces 8 --samples 512
```

Derive why cosine-weighted sampling of a Lambertian BRDF reduces the path weight to its albedo.

```text
BRDF = albedo / pi
PDF  = cos(theta) / pi
weight = BRDF * cos(theta) / PDF = albedo
```

## How can skipping objects preserve the image?

Load Orbital Lattice, switch to the cost view and toggle BVH. Compare the primitive-tests counter. Return to beauty and compare exports with the same seed using `--no-bvh`.

Explain the conditions under which an entire node can be skipped. Why can an axis-parallel ray cause problems with an inverse-direction slab implementation? Read the explicit parallel-axis case in `src/bvh.rs`.

The current hierarchy uses a median split on its longest extent. Implement a surface-area heuristic builder, then measure construction time, rendering time and primitive tests independently. Preserve the randomized accelerated-versus-brute-force test. A lower test count alone does not guarantee a faster renderer.

## Why does opening the lens blur the background?

Enable the lens and right-click first the foreground metal spheres, then the ring. Observe which surface remains sharp as aperture size changes.

Sketch two rays from different points on the lens to the same focal-plane point. Explain why the point where you clicked must be projected onto the camera's forward axis to obtain the focal-plane distance.

Extend the camera test to points near the image corners and different focal distances. Add a polygonal aperture and investigate the resulting shape of out-of-focus highlights.

## Why are some light paths so noisy?

Compare Cornell Chamber at 16, 64 and 256 samples per pixel. Four times as many independent samples should roughly halve the standard error. Glass caustics can converge much more slowly in practice because rare paths contribute large amounts of energy.

The integrator samples both the emitter and the material. Derive the power-heuristic weight for a light sample.

```text
w_light = p_light² / (p_light² + p_material²)
```

Explain why adding both estimates at full weight would count light twice. Identify the matching weight used when a material-sampled path reaches the emitter.

For a deeper implementation project, add visible-normal GGX sampling and compare grazing-angle noise with the current normal-distribution sampling. Then add an emissive rectangle and derive its area-to-solid-angle PDF conversion. Validate the mean brightness over multiple seeds before judging the image by appearance.

## How would you prove it is getting better?

Create a high-sample reference image, compare lower-sample images in linear radiance and measure error alongside elapsed time. Tone mapping and exposure can hide differences, so use the accumulation buffer for numerical comparisons.

Implement an adaptive sampler using online mean and variance estimates. Decide how to keep the stopping criterion from under-sampling rare bright paths. Add a view that displays sample count per pixel and compare error at a fixed time budget.

For the next architectural challenge, support nested dielectric media. Replace the current single absorption state with a medium stack, define entering/exiting behavior at coincident boundaries, and test rays through concentric glass and air shells.

## References

The implementation follows the standard transport and microfacet framework described in [Physically Based Rendering, fourth edition](https://pbr-book.org/4ed/Light_Transport_I_Surface_Reflection/A_Better_Path_Tracer) and its [microfacet theory chapter](https://pbr-book.org/4ed/Reflection_Models/Roughness_Using_Microfacet_Theory). Use those derivations to check the estimator and sampling densities as you extend the code.

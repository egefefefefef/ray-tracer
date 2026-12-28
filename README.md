# Rust ray tracer

Rust port of the original ray tracer. The renderer and library use only the standard library; the default desktop editor uses `eframe`/`egui`. It includes vector and color math, rays, intervals, AABBs/BVH acceleration, spheres (including moving spheres), planes and quads, Lambertian/metal/dielectric/emissive materials, solid/checker/gradient/Perlin/marble/image textures, depth-of-field and motion-blur cameras, two demo scenes, a PPM writer, and unit tests.

## Build and test

Requires Rust 1.81 or newer.

```sh
cargo test
cargo run --release -- image.ppm 400 30 lights
cargo run --release -- --editor
```

CLI: `ray-tracer [output.ppm] [width] [samples] [lights|balls]`. Defaults are `image.ppm`, 400 pixels wide, 30 samples per pixel, and the `lights` scene. The output is ASCII PPM (P3), which can be opened or converted by common image viewers. `--help` prints usage.

Launch the interactive desktop editor with `cargo run --release -- --editor`. The viewport updates geometry immediately as you edit it and supports drag-to-orbit camera navigation; it does not path-trace on every change. Add/edit/remove spheres or import triangulated Wavefront `.obj` models, adjust model position and scale, set materials, and load PNG/JPEG/P3-PPM textures from disk. Use **Final path-trace render** only when you want a high-quality image, then save it as PNG or JPEG. Output is written to the process working directory. The GUI uses `egui`, Rust’s immediate-mode GUI library.

The `Texture::load_ppm` helper accepts ASCII P3 PPM image maps. PPM was chosen to keep the port dependency-free; the original Java version used built-in JPEG/PNG support.

## GitHub Actions release

The `Build and publish release` workflow runs tests on Linux and Windows, builds optimized x86_64 executables, and publishes a GitHub Release with a Linux tarball, a Windows ZIP, and SHA-256 checksums. Run it with **Actions → Build and publish release → Run workflow**, entering a tag such as `v1.0`, or push a `v*` tag.

## Library

The public API is exported from `ray_tracer`: `Vec3`/`Point`/`Color`, `Ray`, `Interval`, `Aabb`, `Hittable`, geometry and material types, `Texture`, `Camera`, `Image`, `RenderConfig`, `render`, `lights_scene`, and `balls_scene`.

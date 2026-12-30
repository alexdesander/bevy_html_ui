# Performance and download size

All numbers are from release builds on Linux with a Ryzen 9 9950X3D2 and its integrated Radeon graphics (Vulkan), and headless Chromium 158 with software rendering (SwiftShader).

## What a frame costs

The HUD of the [benchmark](../src/benchmarks/mod.rs) has 155 elements and 30 bindings at 800 × 600. Ten values change in every frame: texts, the width of a bar and a class.

| Backend | Bindings to encoding | Upload | Recording and submitting |
| --- | ---: | ---: | ---: |
| Native Vulkan | 27.4 µs | 43.8 µs | 256.3 µs |
| Chromium WebGL2 | 58 µs | 7 µs | 6,829 µs |
| Chromium WebGPU | 82 µs | 10 µs | 176 µs |

- The first column is the work of this crate, up to the data for the GPU. The tests fail above 40 µs natively and 500 µs in the browser. The core alone, up to the display list, takes 22.0 µs.
- The other columns are the CPU time to upload the data, and to record and submit the commands, averaged over 100 frames. They include the driver, which software rendering makes slow. They have no limit.
- The GPU needs 478.4 µs to redraw the HUD at 1920 × 1080 on Vulkan.
- **An unchanged HUD costs 90 ns.**

## What loading costs

| Step, for 1,004 elements, 200 rules and 1,900 painted items | Median | Limit |
| --- | ---: | ---: |
| HTML and CSS to a display list, one thread | 5.38 ms | 8 ms |
| The same with Bevy's `ComputeTaskPool` | 3.71 ms | 4 ms |
| Encoding all of it for the GPU | 452.2 µs | |
| Changing one bound text, up to the encoding | 34.7 µs | |

## Keeping it fast

- Animate `transform` and `opacity`. They need no new layout.
- Prefer `data-show` over `data-if` for what toggles often.
- Changing one text lays out only its paragraph and the ancestors.
- A class that changes only colors causes no layout.
- Scrolling moves a transform and repaints nothing.

## Download size

Bevy makes up most of a WebAssembly build. This profile in the game's `Cargo.toml` makes it small.

```toml
[profile.release]
opt-level = "z"
lto = "fat"
codegen-units = 1
panic = "abort"
strip = "debuginfo"
```

Also pass `--remove-name-section --remove-producers-section` to `wasm-bindgen`.

| WebGL2 app with a camera and a sprite | Raw | Gzip |
| --- | ---: | ---: |
| Bevy alone | 13.47 MB | 3.53 MB |
| With this crate and one document | 17.08 MB | 4.94 MB |
| **Difference** | **3.62 MB** | **1.41 MB** |

The numbers leave out JavaScript and assets, and `wasm-opt` was not used. Of the raw difference, 1.1 MB is this crate, 0.9 MB reads and shapes fonts, and up to 0.6 MB is static data.

This profile trades speed for size: the HUD then takes 92 µs on WebGL2 and 100 µs on WebGPU.

The examples are not tuned for size, and also contain 3D rendering. The menu takes 86.0 MB on WebGL2 (13.5 MB with gzip) and 82.3 MB on WebGPU (12.3 MB).

## Measuring

```sh
# The core, then with the plugin
cargo test --release --no-default-features --lib -- --ignored --nocapture --test-threads=1 meets_the_performance_targets
cargo test --release --all-features --lib -- --ignored --nocapture --test-threads=1 meets_the_performance_targets
# The HUD in Chromium
cargo run --release -p web-test -- --only hud
```

Browser timers are coarse, so the browser runs take the median of 21 batches of 50 frames.

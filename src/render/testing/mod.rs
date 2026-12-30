//! Draws documents without a window, for the picture tests.
//!
//! Two test suites use this: the tests of `render/gpu`, which draw with
//! Vulkan, and `tools/web-test`, which draws in a browser.
//!
//! | File | What it holds |
//! | --- | --- |
//! | `renderer` | [`Renderer`], which encodes, uploads and draws |
//! | `document` | making documents without the plugin |
//! | `replay` | bringing a document to the state that a picture was taken in |
//! | `picture` | comparing pictures, and reading and writing their files |
//! | `scenes` | documents that both suites draw, and what they should look like |
//! | `web_scenes` | documents that only the browser suite draws |
//! | `timings` | how long a frame of the HUD benchmark takes |
//! | `readback` | copying a texture to a buffer |
//! | `ui_common` | the cases of `tests/ui`, shared with the other tests |

mod document;
mod picture;
mod readback;
mod renderer;
mod replay;
mod scenes;
mod timings;
#[path = "../../../tests/ui_common/mod.rs"]
pub mod ui_common;
#[cfg(feature = "__testing")]
mod web_scenes;

pub use super::png::{Rgba, decode_png};
pub use picture::{compare, distance, pixels, recorded, write_pictures};
pub use readback::{readback, readback_level};
pub use renderer::Renderer;
#[cfg(test)]
pub(super) use replay::replay;
pub use scenes::{GLYPHS, check_glyphs, check_patched};

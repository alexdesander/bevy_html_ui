//! For tests: what the text shader computes, on the CPU.
//!
//! [`coverage`] and [`paint`] are ports of `slugRender` and `slugPaint` in
//! `shaders/slug.wgsl`. They read the same words and do the same `f32`
//! operations in the same order. So the tests of blobs can check what is
//! drawn without a GPU, and the tests of the renderer can compare the picture
//! of the GPU with these. **A change of one side needs the same change of the
//! other.**
//!
//! In every function `blob` starts at the first word of the blob and may run
//! on past its end, as [`GlyphData::blob`](super::GlyphData::blob) returns
//! it. It must be valid. Then the functions stay inside of the blob and end
//! for every finite sample.

mod coverage;
mod paint;
mod tests;

pub(crate) use coverage::coverage;
pub(super) use coverage::coverage_unbanded;
pub(crate) use paint::paint;

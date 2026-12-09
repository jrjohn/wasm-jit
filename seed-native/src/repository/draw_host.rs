//! `DrawHost` — the drawing primitives of the draw ABI, as a backend contract.
//! Deliberate extension point: `TinySkiaDrawHost` (CPU) today; a vello/GPU
//! backend can implement the same trait later without touching the runtime.

use crate::domain::color::Rgb8;
use crate::domain::error::SeedError;
use crate::domain::frame::Frame;

/// Canvas semantics follow the browser host (`module_script.html`):
/// stroke width 0.95 px, round caps, colour shared by fill and stroke.
pub trait DrawHost: Send {
    /// Re-allocate the surface (device pixels) and the CSS→device scale.
    ///
    /// # Errors
    /// `SeedError::BadSurface` when the size is zero or too large.
    fn resize(&mut self, width: u32, height: u32, scale: f32) -> Result<(), SeedError>;
    /// Clear to transparent (the browser's `clearRect`).
    fn begin_frame(&mut self);
    /// Current fill+stroke colour.
    fn set_color(&mut self, c: Rgb8);
    /// Filled circle.
    fn disc(&mut self, x: f64, y: f64, r: f64);
    /// Outlined circle.
    fn ring(&mut self, x: f64, y: f64, r: f64);
    /// Clockwise arc from `a0` to `a1` (radians), canvas `arc()` rules.
    fn arc(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64);
    /// Line segment.
    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64);
    /// Soft radial halo in the current colour (alpha 0.55 → 0).
    fn glow(&mut self, x: f64, y: f64, r: f64);
    /// Read the surface out as straight-alpha RGBA (comparison / PNG).
    fn snapshot(&self) -> Frame;
    /// Read the surface out as PREMULTIPLIED RGBA — what `CGImage`
    /// (`premultipliedLast`) and Android `Bitmap` (`ARGB_8888`) store natively,
    /// so the per-frame path is a copy, not a per-pixel divide.
    fn snapshot_premultiplied(&self) -> Frame;
}

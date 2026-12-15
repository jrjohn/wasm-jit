//! `SeedRuntime` — loads one draw .wasm and renders frames with it.
//! Deliberate extension point: wasmi (interpreter, iOS-safe) today; a JIT
//! runtime may implement it on platforms that allow JIT.

use crate::domain::error::SeedError;
use crate::domain::frame::Frame;

/// Resource limits a runtime enforces per frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeLimits {
    /// Interpreter fuel units one `run()` call may spend before it is trapped.
    pub fuel_per_frame: u64,
}

impl Default for RuntimeLimits {
    fn default() -> Self {
        // the homepage seeds spend well under 1M per frame (see tests); 50M
        // leaves headroom for richer seeds and still stops a runaway in ~0.1 s.
        Self { fuel_per_frame: 50_000_000 }
    }
}

/// A loaded seed, bound to its drawing backend.
pub trait SeedRuntime: Send {
    /// Resize the surface: `css_w × css_h` logical px at `scale` device px each.
    ///
    /// # Errors
    /// `SeedError::BadSurface` for zero / oversized surfaces.
    fn resize(&mut self, css_w: u32, css_h: u32, scale: f32) -> Result<(), SeedError>;
    /// Run one frame at time `t` seconds. `w_jitter` (0..1) is added to the
    /// width argument, as the browser host does to reseed the sky.
    ///
    /// # Errors
    /// `OutOfFuel` for a runaway seed, `Trap` for any other trap.
    fn render(&mut self, t: f64, w_jitter: f64) -> Result<(), SeedError>;
    /// Pointer state the interaction grants (`mx`/`my`/`down`) read.
    fn set_pointer(&mut self, x: f64, y: f64, down: bool);
    /// The last rendered frame, straight alpha.
    fn frame(&self) -> Frame;
    /// The last rendered frame, premultiplied alpha (the cheap per-frame path).
    fn frame_premultiplied(&self) -> Frame;
    /// Fuel the last frame consumed (for profiling and budget tuning).
    fn last_fuel_used(&self) -> u64;
}

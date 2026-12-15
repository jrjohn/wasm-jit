//! UniFFI-exported `SeedCanvas`: hand it the .wasm bytes, call `render(t)`,
//! get straight RGBA back to blit into a `CGImage` / `Bitmap`.

use std::sync::Mutex;

use crate::container;
use crate::domain::error::SeedError;
use crate::service::{RuntimeLimits, SeedRuntime};

/// Error surface for Swift/Kotlin (flat: message only).
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum SeedFfiError {
    /// The seed was refused or trapped.
    #[error("{0}")]
    Seed(String),
}

impl From<SeedError> for SeedFfiError {
    fn from(e: SeedError) -> Self {
        Self::Seed(e.to_string())
    }
}

/// RGBA pixels of one frame.
#[derive(uniffi::Record)]
pub struct SeedFrame {
    /// width in device pixels
    pub width: u32,
    /// height in device pixels
    pub height: u32,
    /// PREMULTIPLIED RGBA, row-major (`CGImage` `premultipliedLast` / Android `Bitmap`)
    pub rgba: Vec<u8>,
    /// fuel the frame consumed
    pub fuel: u64,
}

/// A loaded draw seed bound to a native surface.
#[derive(uniffi::Object)]
pub struct SeedCanvas {
    inner: Mutex<Box<dyn SeedRuntime>>,
}

#[uniffi::export]
impl SeedCanvas {
    /// Load `wasm`, fence-check it, size the surface.
    ///
    /// # Errors
    /// The seed is refused (ungranted import, invalid module) or the size is bad.
    #[uniffi::constructor]
    #[allow(clippy::needless_pass_by_value)] // UniFFI constructors receive owned byte buffers
    pub fn new(wasm: Vec<u8>, css_width: u32, css_height: u32, scale: f32) -> Result<Self, SeedFfiError> {
        let mut rt = container::native_runtime(&wasm, RuntimeLimits::default())?;
        rt.resize(css_width, css_height, scale)?;
        Ok(Self { inner: Mutex::new(rt) })
    }

    /// Render one frame at `t` seconds and return its pixels.
    ///
    /// # Errors
    /// The frame trapped or ran out of fuel.
    pub fn render(&self, t: f64, w_jitter: f64) -> Result<SeedFrame, SeedFfiError> {
        let mut rt = self.inner.lock().map_err(|_| SeedFfiError::Seed("poisoned".into()))?;
        rt.render(t, w_jitter)?;
        let f = rt.frame_premultiplied();
        Ok(SeedFrame { width: f.width, height: f.height, rgba: f.rgba, fuel: rt.last_fuel_used() })
    }

    /// Feed the pointer (the `mx`/`my`/`down` grants).
    pub fn pointer(&self, x: f64, y: f64, down: bool) {
        if let Ok(mut rt) = self.inner.lock() {
            rt.set_pointer(x, y, down);
        }
    }
}

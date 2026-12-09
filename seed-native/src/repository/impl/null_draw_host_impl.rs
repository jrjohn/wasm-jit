//! A backend that draws nothing: isolates interpreter cost when profiling,
//! and serves as a test double.

use crate::domain::color::Rgb8;
use crate::domain::error::SeedError;
use crate::domain::frame::Frame;
use crate::repository::draw_host::DrawHost;

/// Discards every primitive; counts how many were issued.
#[derive(Debug, Default)]
pub struct NullDrawHost {
    size: (u32, u32),
    /// primitives issued since the last `begin_frame`
    pub calls: u64,
}

impl DrawHost for NullDrawHost {
    fn resize(&mut self, width: u32, height: u32, _scale: f32) -> Result<(), SeedError> {
        self.size = (width, height);
        Ok(())
    }
    fn begin_frame(&mut self) {
        self.calls = 0;
    }
    fn set_color(&mut self, _c: Rgb8) {
        self.calls += 1;
    }
    fn disc(&mut self, _x: f64, _y: f64, _r: f64) {
        self.calls += 1;
    }
    fn ring(&mut self, _x: f64, _y: f64, _r: f64) {
        self.calls += 1;
    }
    fn arc(&mut self, _x: f64, _y: f64, _r: f64, _a0: f64, _a1: f64) {
        self.calls += 1;
    }
    fn line(&mut self, _x1: f64, _y1: f64, _x2: f64, _y2: f64) {
        self.calls += 1;
    }
    fn glow(&mut self, _x: f64, _y: f64, _r: f64) {
        self.calls += 1;
    }
    fn snapshot(&self) -> Frame {
        Frame { width: self.size.0, height: self.size.1, rgba: Vec::new() }
    }
    fn snapshot_premultiplied(&self) -> Frame {
        self.snapshot()
    }
}

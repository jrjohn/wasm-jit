//! CPU raster backend on tiny-skia (pure Rust, no JIT, no GPU — runs anywhere
//! the interpreter runs, including iOS).

use std::f64::consts::{FRAC_PI_2, TAU};

use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, Paint, PathBuilder, Pixmap, Point, RadialGradient,
    Shader, SpreadMode, Stroke, Transform,
};

use crate::domain::color::{Rgb8, GLOW_ALPHA, INITIAL};
use crate::domain::error::SeedError;
use crate::domain::frame::Frame;
use crate::repository::draw_host::DrawHost;

/// Largest accepted surface edge, in device pixels.
const MAX_EDGE: u32 = 8192;
/// The browser host's `ctx.lineWidth`.
const LINE_WIDTH: f32 = 0.95;
/// The browser host draws full circles as `arc(x, y, r, 0, 6.2832)`.
/// (deliberately the host's literal, which is a hair over 2π — not `TAU`).
#[allow(clippy::approx_constant)]
const FULL_TURN: f64 = 6.2832;

/// tiny-skia implementation of [`DrawHost`].
pub struct TinySkiaDrawHost {
    pixmap: Pixmap,
    scale: f32,
    color: Rgb8,
}

impl TinySkiaDrawHost {
    /// A 1×1 surface; call [`DrawHost::resize`] before drawing.
    ///
    /// # Panics
    /// Never: a 1×1 pixmap always allocates.
    #[must_use]
    pub fn new() -> Self {
        Self { pixmap: Pixmap::new(1, 1).expect("1x1 pixmap"), scale: 1.0, color: INITIAL }
    }

    fn paint(&self, alpha: u8) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color_rgba8(self.color.r, self.color.g, self.color.b, alpha);
        p.anti_alias = true;
        p
    }

    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    fn stroke_path(&mut self, path: &tiny_skia::Path) {
        let stroke = Stroke { width: LINE_WIDTH, line_cap: LineCap::Round, ..Stroke::default() };
        let paint = self.paint(255);
        let ts = self.transform();
        self.pixmap.stroke_path(path, &paint, &stroke, ts, None);
    }

    fn fill_path(&mut self, path: &tiny_skia::Path, paint: &Paint<'_>) {
        let ts = self.transform();
        self.pixmap.fill_path(path, paint, FillRule::Winding, ts, None);
    }
}

impl Default for TinySkiaDrawHost {
    fn default() -> Self {
        Self::new()
    }
}

/// Append a clockwise circular arc (canvas `arc(x,y,r,a0,a1,false)`) as cubics.
// f64 → f32 for the rasteriser is intended; x,y,r,k,n are the geometry names
#[allow(clippy::cast_possible_truncation, clippy::many_single_char_names)]
fn arc_path(x: f64, y: f64, r: f64, a0: f64, a1: f64) -> Option<tiny_skia::Path> {
    let r = r.max(0.0);
    if !(x.is_finite() && y.is_finite() && r.is_finite() && a0.is_finite() && a1.is_finite()) {
        return None;
    }
    // HTML canvas: sweep >= 2π draws the full circle; otherwise the end angle
    // is normalised to lie in (a0, a0 + 2π].
    let sweep = if a1 - a0 >= TAU {
        TAU
    } else {
        let s = (a1 - a0).rem_euclid(TAU);
        // exact compare on purpose: canvas treats a non-zero multiple of 2π as a full turn
        #[allow(clippy::float_cmp)]
        let full = s == 0.0 && a1 != a0;
        if full { TAU } else { s }
    };
    let mut pb = PathBuilder::new();
    let p = |a: f64| ((x + r * a.cos()) as f32, (y + r * a.sin()) as f32);
    let (sx, sy) = p(a0);
    pb.move_to(sx, sy);
    if sweep <= 0.0 {
        pb.line_to(sx, sy);
        return pb.finish();
    }
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    let n = ((sweep / FRAC_PI_2).ceil() as usize).max(1);
    #[allow(clippy::cast_precision_loss)]
    let step = sweep / n as f64;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let mut a = a0;
    for _ in 0..n {
        let b = a + step;
        let (c0, s0, c1, s1) = (a.cos(), a.sin(), b.cos(), b.sin());
        pb.cubic_to(
            (x + r * (c0 - k * s0)) as f32,
            (y + r * (s0 + k * c0)) as f32,
            (x + r * (c1 + k * s1)) as f32,
            (y + r * (s1 - k * c1)) as f32,
            (x + r * c1) as f32,
            (y + r * s1) as f32,
        );
        a = b;
    }
    pb.finish()
}

impl DrawHost for TinySkiaDrawHost {
    fn resize(&mut self, width: u32, height: u32, scale: f32) -> Result<(), SeedError> {
        if width == 0 || height == 0 || width > MAX_EDGE || height > MAX_EDGE || scale.is_nan() || scale <= 0.0 {
            return Err(SeedError::BadSurface { width, height });
        }
        self.pixmap = Pixmap::new(width, height).ok_or(SeedError::BadSurface { width, height })?;
        self.scale = scale;
        Ok(())
    }

    fn begin_frame(&mut self) {
        self.pixmap.fill(Color::TRANSPARENT);
    }

    fn set_color(&mut self, c: Rgb8) {
        self.color = c;
    }

    fn disc(&mut self, x: f64, y: f64, r: f64) {
        if let Some(path) = arc_path(x, y, r, 0.0, FULL_TURN) {
            let paint = self.paint(255);
            self.fill_path(&path, &paint);
        }
    }

    fn ring(&mut self, x: f64, y: f64, r: f64) {
        if let Some(path) = arc_path(x, y, r, 0.0, FULL_TURN) {
            self.stroke_path(&path);
        }
    }

    fn arc(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64) {
        if let Some(path) = arc_path(x, y, r, a0, a1) {
            self.stroke_path(&path);
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let mut pb = PathBuilder::new();
        pb.move_to(x1 as f32, y1 as f32);
        pb.line_to(x2 as f32, y2 as f32);
        if let Some(path) = pb.finish() {
            self.stroke_path(&path);
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn glow(&mut self, x: f64, y: f64, r: f64) {
        let r = r.max(0.0);
        if r == 0.0 || !r.is_finite() {
            return;
        }
        let c = self.color;
        let stops = vec![
            GradientStop::new(0.0, Color::from_rgba8(c.r, c.g, c.b, GLOW_ALPHA)),
            GradientStop::new(1.0, Color::from_rgba8(c.r, c.g, c.b, 0)),
        ];
        let centre = Point::from_xy(x as f32, y as f32);
        let Some(shader) = RadialGradient::new(
            centre,
            0.0,
            centre,
            r as f32,
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        let Some(path) = arc_path(x, y, r, 0.0, FULL_TURN) else { return };
        let mut paint = Paint { shader, ..Paint::default() };
        paint.anti_alias = true;
        if matches!(paint.shader, Shader::SolidColor(_)) {
            return;
        }
        self.fill_path(&path, &paint);
    }

    fn snapshot(&self) -> Frame {
        let mut rgba = Vec::with_capacity(self.pixmap.data().len());
        for p in self.pixmap.pixels() {
            let c = p.demultiply();
            rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
        Frame { width: self.pixmap.width(), height: self.pixmap.height(), rgba }
    }

    fn snapshot_premultiplied(&self) -> Frame {
        Frame { width: self.pixmap.width(), height: self.pixmap.height(), rgba: self.pixmap.data().to_vec() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disc_paints_its_centre_and_not_far_away() {
        let mut h = TinySkiaDrawHost::new();
        h.resize(40, 40, 1.0).unwrap();
        h.begin_frame();
        h.set_color(Rgb8 { r: 255, g: 0, b: 0 });
        h.disc(20.0, 20.0, 8.0);
        let f = h.snapshot();
        let px = |x: usize, y: usize| &f.rgba[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4];
        assert_eq!(px(20, 20), &[255, 0, 0, 255]);
        assert_eq!(px(2, 2)[3], 0);
    }

    #[test]
    fn zero_surface_is_refused() {
        let mut h = TinySkiaDrawHost::new();
        assert!(h.resize(0, 10, 1.0).is_err());
    }

    #[test]
    fn reversed_arc_wraps_like_canvas() {
        // a1 < a0 → canvas sweeps clockwise the long way round, not nothing
        assert!(arc_path(0.0, 0.0, 10.0, 3.0, 1.0).is_some());
    }
}

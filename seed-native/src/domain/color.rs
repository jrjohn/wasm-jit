//! Colour semantics of the draw ABI, bit-for-bit the browser host's:
//! `hue(v)` = `hsl(v*360, 62%, 62%)`, `hsl(h,s,l)` with h wrapped and s,l
//! clamped, `rgb(r,g,b)` = `clamp(x*255) | 0` (truncation, as JS does).

/// An 8-bit sRGB colour, the precision a CSS colour string resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb8 {
    /// red
    pub r: u8,
    /// green
    pub g: u8,
    /// blue
    pub b: u8,
}

/// The initial colour before any `hue/rgb/hsl` call (canvas default: black).
pub const INITIAL: Rgb8 = Rgb8 { r: 0, g: 0, b: 0 };

/// `glow()`'s centre alpha: the host writes `hsla(..., 0.55)`, which the
/// browser quantises to `round(0.55 * 255) = 140`.
pub const GLOW_ALPHA: u8 = 140;

fn wrap01(v: f64) -> f64 {
    ((v % 1.0) + 1.0) % 1.0
}

fn to_u8_round(v: f64) -> u8 {
    // value is clamped to 0..=255 first, so the cast cannot truncate or wrap
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    out
}

/// CSS `hsl()` → sRGB (CSS Color 4 algorithm), each channel rounded to 8 bits.
#[must_use]
#[allow(clippy::many_single_char_names)] // h,s,l,k,a are the CSS Color 4 spec names
pub fn from_hsl(h: f64, s: f64, l: f64) -> Rgb8 {
    let h = wrap01(h) * 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let f = |n: f64| {
        let k = (n + h / 30.0) % 12.0;
        let a = s * l.min(1.0 - l);
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    Rgb8 { r: to_u8_round(f(0.0)), g: to_u8_round(f(8.0)), b: to_u8_round(f(4.0)) }
}

/// The draw ABI's `hue(v)`: fixed saturation 62 %, lightness 62 %.
#[must_use]
pub fn from_hue(v: f64) -> Rgb8 {
    from_hsl(v, 0.62, 0.62)
}

/// The draw ABI's `rgb(r,g,b)`: `Math.max(0, Math.min(255, x*255)) | 0`.
#[must_use]
pub fn from_rgb(r: f64, g: f64, b: f64) -> Rgb8 {
    // clamped to 0..=255 before the cast; `as u8` truncates toward zero exactly like JS `| 0`
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let q = |x: f64| {
        let v = (x * 255.0).clamp(0.0, 255.0);
        if v.is_nan() { 0 } else { v as u8 }
    };
    Rgb8 { r: q(r), g: q(g), b: q(b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_primaries() {
        assert_eq!(from_hsl(0.0, 1.0, 0.5), Rgb8 { r: 255, g: 0, b: 0 });
        assert_eq!(from_hsl(1.0 / 3.0, 1.0, 0.5), Rgb8 { r: 0, g: 255, b: 0 });
        assert_eq!(from_hsl(-1.0 / 3.0, 1.0, 0.5), Rgb8 { r: 0, g: 0, b: 255 });
    }

    #[test]
    fn rgb_truncates_like_js() {
        assert_eq!(from_rgb(0.999, 2.0, -1.0), Rgb8 { r: 254, g: 255, b: 0 });
    }
}

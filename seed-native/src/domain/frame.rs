//! A rendered frame: straight (non-premultiplied) RGBA8, row-major, the same
//! layout a browser's `getImageData` returns, so both sides compare 1:1.

/// One frame of pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// width in pixels
    pub width: u32,
    /// height in pixels
    pub height: u32,
    /// `width * height * 4` bytes of straight-alpha RGBA
    pub rgba: Vec<u8>,
}

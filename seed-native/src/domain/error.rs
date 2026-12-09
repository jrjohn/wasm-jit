//! Errors a seed can cause. Every variant is a *refusal* or a *trap*: the host
//! never panics on behalf of a seed.

/// Why a seed could not be loaded or could not finish a frame.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SeedError {
    /// The bytes are not a valid WebAssembly module.
    #[error("invalid module: {0}")]
    InvalidModule(String),
    /// The module asks for an import the draw grants do not include (or with
    /// the wrong signature, or a non-function import) — refused before instantiation.
    #[error("ungranted import {module}.{name}: {reason}")]
    UngrantedImport {
        /// import module namespace
        module: String,
        /// import field name
        name: String,
        /// why it was refused
        reason: String,
    },
    /// The module does not export `run(t, w, h)` with the draw ABI signature.
    #[error("missing or mistyped export run(f64,f64,f64)->f64: {0}")]
    BadEntry(String),
    /// The frame exhausted its instruction budget (runaway loop).
    #[error("fuel exhausted: the frame exceeded {budget} units")]
    OutOfFuel {
        /// the per-frame budget that was exceeded
        budget: u64,
    },
    /// Any other wasm trap (unreachable, integer divide by zero, ...).
    #[error("trap: {0}")]
    Trap(String),
    /// The surface could not be created (zero or oversized dimensions).
    #[error("bad surface size {width}x{height}")]
    BadSurface {
        /// requested width in pixels
        width: u32,
        /// requested height in pixels
        height: u32,
    },
}

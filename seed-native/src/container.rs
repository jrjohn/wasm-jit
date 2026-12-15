//! Composition root — the ONLY module that names concrete implementations.
//! Swap the draw backend (vello/GPU) or the runtime here, nowhere else.

use crate::domain::error::SeedError;
use crate::repository::r#impl::{NullDrawHost, TinySkiaDrawHost};
use crate::service::r#impl::WasmiSeedRuntime;
use crate::service::{RuntimeLimits, SeedRuntime};

/// Build the default native stack: wasmi interpreter + tiny-skia raster.
///
/// # Errors
/// Any load-time refusal from the runtime (invalid module, ungranted import...).
pub fn native_runtime(wasm: &[u8], limits: RuntimeLimits) -> Result<Box<dyn SeedRuntime>, SeedError> {
    let host = Box::new(TinySkiaDrawHost::new());
    Ok(Box::new(WasmiSeedRuntime::load(wasm, host, limits)?))
}

/// Interpreter only, drawing discarded — for profiling the runtime cost.
///
/// # Errors
/// Same as [`native_runtime`].
pub fn interpreter_only_runtime(wasm: &[u8], limits: RuntimeLimits) -> Result<Box<dyn SeedRuntime>, SeedError> {
    Ok(Box::new(WasmiSeedRuntime::load(wasm, Box::new(NullDrawHost::default()), limits)?))
}

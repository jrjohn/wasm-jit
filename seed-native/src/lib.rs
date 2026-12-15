//! seed-native — the same draw `.wasm` the browser runs, on iOS / Android /
//! desktop: wasmi interprets it (no JIT: iOS forbids it), tiny-skia paints it.
//!
//! Layers (arcana): `handler` (`UniFFI`) → `service` (`SeedRuntime`) →
//! `repository` (`DrawHost`) → `domain`; `container` is the only place that
//! names the `*Impl`-style concrete types.

pub mod container;
pub mod domain;
pub mod handler;
pub mod repository;
pub mod service;

pub use domain::error::SeedError;
pub use domain::frame::Frame;

uniffi::setup_scaffolding!();

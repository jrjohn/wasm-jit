//! Execution: run a draw seed's `run(t, w, h)` against a [`DrawHost`].
pub mod r#impl;
pub mod seed_runtime;

pub use seed_runtime::{RuntimeLimits, SeedRuntime};

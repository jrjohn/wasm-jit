//! Output port: where a seed's drawing primitives land. A seed never sees this
//! trait — the runtime routes the granted imports into it.
pub mod draw_host;
pub mod r#impl;

pub use draw_host::DrawHost;

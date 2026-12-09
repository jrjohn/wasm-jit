//! The draw capability grants — the ONLY imports a draw seed may receive.
//! Mirrors `wasm_jit::DRAW_IMPORTS` (src/lib.rs); a test in `tests/` pins
//! the two tables together so they cannot drift.

/// One granted host function: `env.<name>(f64 × arity) -> f64?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    /// import field name (module is always `env`)
    pub name: &'static str,
    /// number of f64 parameters
    pub arity: usize,
    /// whether it returns one f64
    pub returns: bool,
}

/// Import namespace every grant lives in.
pub const MODULE: &str = "env";

/// The 15 draw grants: 10 drawing primitives + the interaction loop.
pub const DRAW_GRANTS: [Grant; 15] = [
    Grant { name: "sin", arity: 1, returns: true },
    Grant { name: "cos", arity: 1, returns: true },
    Grant { name: "hue", arity: 1, returns: false },
    Grant { name: "rgb", arity: 3, returns: false },
    Grant { name: "hsl", arity: 3, returns: false },
    Grant { name: "disc", arity: 3, returns: false },
    Grant { name: "ring", arity: 3, returns: false },
    Grant { name: "arc", arity: 5, returns: false },
    Grant { name: "line", arity: 4, returns: false },
    Grant { name: "glow", arity: 3, returns: false },
    Grant { name: "mx", arity: 0, returns: true },
    Grant { name: "my", arity: 0, returns: true },
    Grant { name: "down", arity: 0, returns: true },
    Grant { name: "get", arity: 1, returns: true },
    Grant { name: "set", arity: 2, returns: false },
];

/// Look up a grant by name.
#[must_use]
pub fn find(name: &str) -> Option<Grant> {
    DRAW_GRANTS.iter().copied().find(|g| g.name == name)
}

/// Host-owned data root size (`get`/`set` slots).
pub const DATA_SLOTS: usize = 32;

//! Compile a seed with contracts and write the .wasm, so a JS host can show
//! the trap → `violated` → explanation loop end to end.
//!
//!   cargo run --example contract_trap -- out.wasm
//!   node tools/contract_trap.mjs out.wasm
use wasm_jit::{codegen, parser};

pub const SEED: &str = "require n >= 0.0;\nlet x = n * 2.0;\nensure result < 100.0;\nx";

fn main() {
    let out = std::env::args().nth(1).expect("usage: contract_trap <out.wasm>");
    let prog = parser::parse(SEED).expect("seed parses");
    let bytes = codegen::compile(&prog).expect("seed compiles");
    std::fs::write(&out, bytes).expect("write wasm");
    for id in 1..=prog.contracts.len() as u32 {
        println!("{id}\t{}", prog.explain_violation(id).unwrap());
    }
}

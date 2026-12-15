//! Compile every cell source read from stdin (one JSON string per line) under
//! the ABIs a seed host uses, and print one fingerprint line per cell:
//! `<abi>\t<fnv64 of the wasm bytes>\t<len>` or `<abi>\tERR`.
//! Used by tools/compare_cells.sh to prove a compiler change leaves the bytes
//! of existing cells untouched. Only `parser::parse` / `codegen::compile_with_opts`
//! and the public ABI constants are used, so the same file builds on older revisions.
use std::io::BufRead;
use wasm_jit::{codegen, parser};

fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h ^= u64::from(x);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn main() {
    use codegen::HostFn;
    const FIELD_PARAMS: [&str; 3] = ["t", "gw", "gh"];
    const FIELD_IMPORTS: [HostFn; 6] = [
        HostFn { name: "sin", n_args: 1, returns: true },
        HostFn { name: "cos", n_args: 1, returns: true },
        HostFn { name: "get", n_args: 1, returns: true },
        HostFn { name: "set", n_args: 2, returns: false },
        HostFn { name: "fr", n_args: 3, returns: true },
        HostFn { name: "fw", n_args: 4, returns: false },
    ];
    // Every ABI a host compiles cells under; the first that accepts a cell wins
    // (same order on both revisions, so the fingerprint is comparable).
    let abis: [(&str, &[&str], &[HostFn], u32); 8] = [
        ("ui", &wasm_jit::UI_PARAMS, &wasm_jit::UI_IMPORTS, 200_000),
        ("draw", &wasm_jit::DRAW_PARAMS, &wasm_jit::DRAW_IMPORTS, 2_000_000),
        ("field", &FIELD_PARAMS, &FIELD_IMPORTS, 2_000_000),
        ("entity", &wasm_jit::ENTITY_PARAMS, &wasm_jit::ENTITY_IMPORTS, 200_000),
        ("skin", &wasm_jit::SKIN_PARAMS, &wasm_jit::SKIN_IMPORTS, 300_000),
        ("draw3d", &wasm_jit::DRAW3D_PARAMS, &wasm_jit::DRAW3D_IMPORTS, 5_000_000),
        ("sound", &wasm_jit::SOUND_PARAMS, &wasm_jit::SOUND_IMPORTS, 4096),
        ("widget", &wasm_jit::WIDGET_PARAMS, &wasm_jit::WIDGET_IMPORTS, 300_000),
    ];
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("stdin");
        let src = parse_json_string(&line);
        let mut out = String::from("none\tERR");
        for (name, params, imports, fuel) in abis {
            let Ok(prog) = parser::parse(&src) else { break };
            if let Ok(bytes) = codegen::compile_with_opts(
                &prog,
                params,
                imports,
                codegen::CompileOpts { fuel: Some(fuel), memory_pages: None },
            ) {
                out = format!("{name}\t{:016x}\t{}", fnv(&bytes), bytes.len());
                break;
            }
        }
        println!("{out}");
    }
}

/// Minimal JSON string decoder (the input is produced by JSON.stringify).
fn parse_json_string(s: &str) -> String {
    let s = s.trim();
    let inner = &s[1..s.len() - 1];
    let mut out = String::new();
    let mut it = inner.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('u') => {
                let h: String = it.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&h, 16).unwrap_or(0xfffd)).unwrap_or('\u{fffd}'));
            }
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

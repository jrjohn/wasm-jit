//! Compile seed-language cells that use `if … else` values and the date
//! helpers, under the seed UI fence, and write one .wasm per cell so a JS
//! host can run them with a fake clock.
//!
//!   cargo run --example dsl_dates -- /tmp/dsl
//!   node tools/dsl_dates.mjs /tmp/dsl
use wasm_jit::{codegen, parser, UI_IMPORTS, UI_PARAMS};

/// (file name, source). Golden values live in tools/dsl_dates.mjs.
pub const CELLS: [(&str, &str); 4] = [
    // 下班倒數: minutes from now to 18:00 (wraps to tomorrow after 18:00)
    ("countdown", "minutes_until(now(), time(18.0, 0.0))"),
    // 滿 100 打 9 折,否則原價
    ("discount", "let price = x;\nrequire price >= 0.0;\nlet pay = if price >= 100.0 { price * 0.9 } else { price };\nensure result <= price;\npay"),
    // 離聖誕節還有幾天
    ("xmas", "date(2026.0, 12.0, 25.0) - today()"),
    // 今天星期幾 (0=日) / 週末給 1
    ("weekend", "let w = weekday(today());\nif w == 0.0 { 1.0 } else if w == 6.0 { 1.0 } else { 0.0 }"),
];

fn main() {
    let dir = std::env::args().nth(1).expect("usage: dsl_dates <out-dir>");
    std::fs::create_dir_all(&dir).expect("mkdir");
    for (name, src) in CELLS {
        let prog = parser::parse(src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let bytes = codegen::compile_with_opts(
            &prog,
            &UI_PARAMS,
            &UI_IMPORTS,
            codegen::CompileOpts { fuel: Some(200_000), memory_pages: None },
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        std::fs::write(format!("{dir}/{name}.wasm"), bytes).expect("write");
    }
    println!("wrote {} cells to {dir}", CELLS.len());
}

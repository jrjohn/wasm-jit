//! Dev tool for the `PoC` measurements (not shipped in the app).
//!   seed-render render  <seed.wasm> <w> <h> <t> <jitter> <out.rgba> <out.png>
//!   seed-render bench|bench-interp <seed.wasm> <w> <h> <t> <frames>
//!   seed-render compare <a.rgba> <b.rgba> <w> <h> <bg-hex> <tol> <diff.png>

// a measurement CLI: positional args and pixel maths read clearest with short names
#![allow(clippy::many_single_char_names, clippy::cast_possible_truncation)]

use std::process::ExitCode;

use seed_native::container;
use seed_native::service::RuntimeLimits;

fn arg<T: std::str::FromStr>(a: &[String], i: usize) -> T {
    a.get(i).and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("bad arg {i}"))
}

fn write_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let f = std::fs::File::create(path).expect("create png");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("png header").write_image_data(rgba).expect("png data");
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

/// Straight RGBA composited over an opaque background, 8-bit (what a user sees).
fn over(px: &[u8], bg: [u8; 3]) -> [f64; 3] {
    let a = f64::from(px[3]) / 255.0;
    [0, 1, 2].map(|c| f64::from(px[c]) * a + f64::from(bg[c]) * (1.0 - a))
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("render") => {
            let wasm = std::fs::read(&a[2]).expect("read wasm");
            let mut rt = container::native_runtime(&wasm, RuntimeLimits::default()).expect("load");
            rt.resize(arg(&a, 3), arg(&a, 4), 1.0).expect("resize");
            rt.render(arg(&a, 5), arg(&a, 6)).expect("render");
            let f = rt.frame();
            std::fs::write(&a[7], &f.rgba).expect("write rgba");
            write_png(&a[8], f.width, f.height, &f.rgba);
            println!("ok fuel={}", rt.last_fuel_used());
        }
        Some(mode @ ("bench" | "bench-interp")) => {
            let wasm = std::fs::read(&a[2]).expect("read wasm");
            let mut rt = if mode == "bench" {
                container::native_runtime(&wasm, RuntimeLimits::default())
            } else {
                container::interpreter_only_runtime(&wasm, RuntimeLimits::default())
            }
            .expect("load");
            rt.resize(arg(&a, 3), arg(&a, 4), 1.0).expect("resize");
            let t0: f64 = arg(&a, 5);
            let n: u32 = arg(&a, 6);
            let mut ms = Vec::new();
            for i in 0..n {
                let s = std::time::Instant::now();
                rt.render(t0 + f64::from(i) / 60.0, 0.5).expect("render");
                if std::env::var_os("NO_READOUT").is_none() {
                    let f = rt.frame_premultiplied(); // the app's per-frame readout path
                    std::hint::black_box(&f);
                }
                ms.push(s.elapsed().as_secs_f64() * 1000.0);
            }
            ms.sort_by(f64::total_cmp);
            println!(
                "{{\"frames\":{n},\"median_ms\":{:.3},\"p95_ms\":{:.3},\"max_ms\":{:.3},\"fuel\":{}}}",
                percentile(&ms, 0.5),
                percentile(&ms, 0.95),
                ms[ms.len() - 1],
                rt.last_fuel_used()
            );
        }
        Some("compare") => {
            let x = std::fs::read(&a[2]).expect("a");
            let y = std::fs::read(&a[3]).expect("b");
            let (w, h): (u32, u32) = (arg(&a, 4), arg(&a, 5));
            let bg = u32::from_str_radix(a[6].trim_start_matches('#'), 16).expect("bg hex");
            let bg = [(bg >> 16) as u8, (bg >> 8) as u8, bg as u8];
            let tol: f64 = arg(&a, 7);
            assert_eq!(x.len(), y.len(), "size mismatch");
            let (mut over_tol, mut any, mut sum, mut max, mut painted) = (0u64, 0u64, 0.0, 0.0f64, 0u64);
            let mut diff = Vec::with_capacity(x.len());
            for (p, q) in x.as_chunks::<4>().0.iter().zip(y.as_chunks::<4>().0.iter()) {
                let (cp, cq) = (over(p, bg), over(q, bg));
                let d = (0..3).map(|c| (cp[c] - cq[c]).abs()).fold(0.0, f64::max);
                if p[3] > 0 || q[3] > 0 { painted += 1; }
                if d >= 1.0 { any += 1; }
                if d > tol { over_tol += 1; }
                sum += d;
                max = max.max(d);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let v = (d * 4.0).min(255.0) as u8;
                diff.extend_from_slice(&[v, if d > tol { 0 } else { v }, if d > tol { 0 } else { v }, 255]);
            }
            write_png(&a[8], w, h, &diff);
            let n = f64::from(w * h);
            #[allow(clippy::cast_precision_loss)]
            let pct = |c: u64| c as f64 / n * 100.0;
            println!(
                "{{\"pixels\":{},\"painted\":{painted},\"diff_ge1\":{any},\"diff_ge1_pct\":{:.4},\"over_tol\":{over_tol},\"over_tol_pct\":{:.4},\"mean\":{:.4},\"max\":{max:.1},\"tol\":{tol}}}",
                w * h, pct(any), pct(over_tol), sum / n
            );
        }
        _ => {
            eprintln!("usage: seed-render render|bench|compare ...");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

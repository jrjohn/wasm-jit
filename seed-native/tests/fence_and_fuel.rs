//! The two safety properties of the native runtime:
//! 1. a module asking for anything outside the draw grants is refused at load;
//! 2. a runaway frame is stopped by the fuel budget, and the runtime survives.

use seed_native::container;
use seed_native::domain::grants::DRAW_GRANTS;
use seed_native::service::RuntimeLimits;
use seed_native::SeedError;

fn load(wat_src: &str) -> Result<Box<dyn seed_native::service::SeedRuntime>, SeedError> {
    let wasm = wat::parse_str(wat_src).expect("wat");
    container::native_runtime(&wasm, RuntimeLimits { fuel_per_frame: 1_000_000 })
}

const RUN_OK: &str = r#"(func (export "run") (param f64 f64 f64) (result f64) f64.const 0)"#;

#[test]
fn ungranted_function_import_is_refused() {
    let r = load(&format!(r#"(module (import "env" "fetch" (func (param f64))) {RUN_OK})"#));
    assert!(matches!(r, Err(SeedError::UngrantedImport { ref name, .. }) if name == "fetch"), "{:?}", r.err());
}

#[test]
fn foreign_namespace_is_refused() {
    let r = load(&format!(r#"(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32))) {RUN_OK})"#));
    assert!(matches!(r, Err(SeedError::UngrantedImport { .. })));
}

#[test]
fn memory_import_is_refused() {
    let r = load(&format!(r#"(module (import "env" "memory" (memory 1)) {RUN_OK})"#));
    assert!(matches!(r, Err(SeedError::UngrantedImport { ref reason, .. }) if reason.contains("function")));
}

#[test]
fn granted_name_with_wrong_signature_is_refused() {
    // `disc` is granted as (f64,f64,f64) — an i32 variant must not slip through
    let r = load(&format!(r#"(module (import "env" "disc" (func (param i32 i32 i32))) {RUN_OK})"#));
    assert!(matches!(r, Err(SeedError::UngrantedImport { ref name, .. }) if name == "disc"));
}

#[test]
fn granted_imports_load_and_draw() {
    let mut rt = load(
        r#"(module (import "env" "disc" (func $disc (param f64 f64 f64)))
            (func (export "run") (param f64 f64 f64) (result f64)
              f64.const 10 f64.const 10 f64.const 5 call $disc f64.const 0))"#,
    )
    .expect("granted module loads");
    rt.resize(20, 20, 1.0).unwrap();
    rt.render(0.0, 0.0).unwrap();
    let f = rt.frame();
    assert_eq!(f.rgba[(10 * 20 + 10) * 4 + 3], 255, "disc painted its centre");
}

#[test]
fn runaway_loop_is_stopped_by_fuel_and_runtime_survives() {
    let mut rt = load(
        r#"(module (global $n (mut i32) (i32.const 0))
            (func (export "run") (param f64 f64 f64) (result f64)
              ;; first frame: spin forever; later frames: return immediately
              global.get $n i32.const 1 i32.add global.set $n
              global.get $n i32.const 1 i32.eq
              if loop br 0 end end
              f64.const 0))"#,
    )
    .expect("loads");
    rt.resize(8, 8, 1.0).unwrap();
    let started = std::time::Instant::now();
    assert_eq!(rt.render(0.0, 0.0), Err(SeedError::OutOfFuel { budget: 1_000_000 }));
    assert!(started.elapsed().as_secs() < 2, "fuel must stop the loop quickly");
    // the budget is per frame: the next frame gets a full tank again
    assert_eq!(rt.render(0.0, 0.0), Ok(()));
}

#[test]
fn grants_table_matches_the_compiler_abi() {
    let ours: Vec<_> = DRAW_GRANTS.iter().map(|g| (g.name, u32::try_from(g.arity).unwrap(), g.returns)).collect();
    let theirs: Vec<_> = wasm_jit::DRAW_IMPORTS.iter().map(|h| (h.name, h.n_args, h.returns)).collect();
    assert_eq!(ours, theirs, "seed-native grants drifted from wasm_jit::DRAW_IMPORTS");
}

#[test]
fn compiled_dsl_seed_runs_natively() {
    let prog = wasm_jit::parser::parse("hue(0.5);\ndisc(w * 0.5, h * 0.5, 10.0 + sin(t));\n0.0").unwrap();
    let wasm = wasm_jit::codegen::compile_with(&prog, &wasm_jit::DRAW_PARAMS, &wasm_jit::DRAW_IMPORTS).unwrap();
    let mut rt = container::native_runtime(&wasm, RuntimeLimits::default()).unwrap();
    rt.resize(40, 40, 1.0).unwrap();
    rt.render(1.0, 0.0).unwrap();
    assert_eq!(rt.frame().rgba[(20 * 40 + 20) * 4 + 3], 255);
}

#[test]
fn homepage_seeds_render_within_budget() {
    for th in ["light", "dark"] {
        let wasm = std::fs::read(format!("{}/fixtures/homepage-{th}.wasm", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut rt = container::native_runtime(&wasm, RuntimeLimits::default()).unwrap();
        rt.resize(960, 540, 1.0).unwrap();
        rt.render(5.0, 0.5).unwrap();
        let painted = rt.frame().rgba.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
        assert!(painted > 10_000, "{th}: only {painted} px painted");
        assert!(rt.last_fuel_used() < RuntimeLimits::default().fuel_per_frame / 10, "{th}: fuel {}", rt.last_fuel_used());
    }
}

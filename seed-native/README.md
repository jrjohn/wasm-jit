# seed-native — the same draw `.wasm`, on iOS / Android / desktop

The browser runs a wasm-jit `draw` seed by handing it a `<canvas>`. This crate
runs **the identical `.wasm` bytes** natively: [wasmi](https://github.com/wasmi-labs/wasmi)
interprets it (pure-Rust interpreter — iOS forbids JIT, so wasmtime's JIT is not an option),
[tiny-skia](https://github.com/linebender/tiny-skia) paints the primitives into a pixmap,
and UniFFI hands that bitmap to Swift and Kotlin. One seed, one fence, every screen.

```
 Swift / Kotlin  ──UniFFI──▶ handler::ffi::SeedCanvas
                                 │
                       container::native_runtime   (the only place naming concrete types)
                                 │
        service::SeedRuntime ◀── WasmiSeedRuntime (wasmi, fuel-metered, import fence)
                                 │  routes env.* grants
        repository::DrawHost ◀── TinySkiaDrawHost (CPU raster)   ·  NullDrawHost (profiling)
                                 │
                             domain (colour maths, grants table, errors, Frame)
```

## Features

- Import fence: only the 15 draw grants are linked; any other import is refused at load
- Fuel budget per frame stops runaway loops; the next frame starts with a full tank
- Browser-identical drawing semantics (colours, stroke width 0.95, round caps, canvas arc rules, radial glow)
- UniFFI bindings for Swift and Kotlin (`SeedCanvas`, premultiplied RGBA frames)
- Pluggable backends: `DrawHost` and `SeedRuntime` are traits (vello/GPU or a JIT runtime can be added in `container.rs`)

## Measure

```bash
scripts/compile_seeds.sh                 # homepage-{light,dark}.dsl → fixtures/*.wasm (real compiler)
cargo test -p seed-native
cargo run --release -p seed-native --bin seed-render -- bench fixtures/homepage-dark.wasm 960 540 5 600
node tools/run_browser.mjs fixtures/homepage-dark.wasm 960 540 5 0.5 600 /tmp/web.rgba /tmp/web.json
```

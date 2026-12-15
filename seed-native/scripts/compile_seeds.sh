#!/usr/bin/env bash
# Compile the homepage hero seeds with the REAL wasm-jit pipeline (the same
# draw_seed example build_manifest.py uses to bake the hero) into fixtures/.
set -euo pipefail
cd "$(dirname "$0")/../.."
for th in light dark; do
  cargo run -q --release --example draw_seed -- "examples/homepage-$th.dsl" \
    | base64 -d > "seed-native/fixtures/homepage-$th.wasm"
done
ls -l seed-native/fixtures/*.wasm

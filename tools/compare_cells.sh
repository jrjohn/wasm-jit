#!/bin/bash
# Prove a compiler change keeps existing cells byte-identical.
#   bash tools/compare_cells.sh <base-ref> <cells.jsonl>
# Builds examples/cell_fingerprint.rs on <base-ref> (in a temp worktree) and on
# the current checkout, fingerprints every cell, and prints identical / changed.
set -euo pipefail
BASE="$1"; CELLS="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
ROOT="$(git rev-parse --show-toplevel)"
TMP="$(mktemp -d)"
trap 'git -C "$ROOT" worktree remove --force "$TMP/base" >/dev/null 2>&1 || true; rm -rf "$TMP"' EXIT
git -C "$ROOT" worktree add -q --detach "$TMP/base" "$BASE"
cp "$ROOT/examples/cell_fingerprint.rs" "$TMP/base/examples/"
(cd "$TMP/base" && CARGO_TARGET_DIR="$ROOT/target/compare-base" cargo run -q -p wasm-jit --example cell_fingerprint < "$CELLS") > "$TMP/base.txt"
(cd "$ROOT" && cargo run -q -p wasm-jit --example cell_fingerprint < "$CELLS") > "$TMP/head.txt"
total=$(wc -l < "$CELLS" | tr -d ' ')
same=0; changed=0; n=0
while IFS= read -r a && IFS= read -r b <&3; do
  n=$((n+1))
  if [ "$a" = "$b" ]; then same=$((same+1)); else changed=$((changed+1)); echo "cell $n: base=[$a] head=[$b]"; fi
done < "$TMP/base.txt" 3< "$TMP/head.txt"
echo "cells: $total  identical: $same  changed: $changed"
[ "$changed" = 0 ]

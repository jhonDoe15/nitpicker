#!/usr/bin/env bash
# Rebuilds every committed WebAssembly rule plugin from its source, in place: the example plugins of
# docs/custom-rules/plugins and the engine's test fixtures. Each example keeps its own copy of the interface, which
# must match engine/wit/rule.wit. With --check it then fails when a rebuilt plugin or a copy differs from the one
# committed. For CI and maintainers; the plugin guide gives the commands for each platform. Needs the Rust toolchain each crate pins (with the wasm32-unknown-unknown target), Go 1.27 and
# TinyGo 0.45.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
examples="$root/docs/custom-rules/plugins"
fixtures="$root/engine/tests/fixtures/plugins"

for copy in "$examples"/*/wit/rule.wit; do
  cp "$root/engine/wit/rule.wit" "$copy"
done

rust() {
  local crate=$1 out=$2 target_dir=$3
  (cd "$crate" && cargo build --release --locked --target wasm32-unknown-unknown --target-dir "$target_dir")
  install -m 644 "$target_dir/wasm32-unknown-unknown/release/$(basename "$crate" | tr - _).wasm" "$out"
}

rust "$examples/max-early-returns" "$examples/max-early-returns/max-early-returns.wasm" "$examples/max-early-returns/.target"
for crate in max-guard-clauses probe; do
  rust "$fixtures/$crate" "$fixtures/$crate.wasm" "$fixtures/$crate/target"
done

kept=$(mktemp -d)
(cd "$examples/max-use-state" && mv internal "$kept/internal" &&
  if ! go run go.bytecodealliance.org/cmd/wit-bindgen-go@v0.7.0 generate --world plugin --out internal ./wit/rule.wit; then
    rm -rf internal && mv "$kept/internal" internal && exit 1
  fi &&
  tinygo build -target=wasm-unknown -opt=s -no-debug -o max-use-state.wasm .)
rm -rf "$kept"

if [[ "${1:-}" == "--check" ]]; then
  changed=$(git -C "$root" status --porcelain -- docs/custom-rules/plugins engine/tests/fixtures/plugins)
  if [[ -n "$changed" ]]; then
    echo "$changed" >&2
    echo "The committed rule plugins differ from a rebuild of their source; run scripts/rule-plugins/rebuild.sh" >&2
    exit 1
  fi
fi

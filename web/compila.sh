#!/usr/bin/env bash
# Deja la web lista para publicar en la carpeta indicada. Uso: bash web/compila.sh <carpeta>
# Necesita clang y wasm-bindgen 0.2.129 (cargo install wasm-bindgen-cli --version 0.2.129).
set -euo pipefail
aqui=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$1"
sale=$(cd "$1" && pwd)
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$aqui/../.build}"
export CC_wasm32_unknown_unknown="${CC_wasm32_unknown_unknown:-clang}"
export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='-C link-arg=-zstack-size=33554432'
cd "$aqui/../app"
cargo +1.95.0 build -p tiza --bin tiza --profile web --target wasm32-unknown-unknown
cp "$aqui"/*.{html,css,js,png,webmanifest} "$sale"/
wasm-bindgen --target web --no-typescript --out-dir "$sale" --out-name tiza "$CARGO_TARGET_DIR/wasm32-unknown-unknown/web/tiza.wasm"
# El lector de fórmulas, que se descarga aparte y sólo si se usa. Con instrucciones vectoriales lee mucho más rápido.
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='-C target-feature=+simd128' cargo +1.95.0 build -p lector-web --profile web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir "$sale" --out-name lector "$CARGO_TARGET_DIR/wasm32-unknown-unknown/web/lector_web.wasm"
cp crates/lector/modelo/{mira,escribe}.onnx "$sale"/
# Lo que pesa, para que la página pueda decir cuánto falta.
sed -i "s/data-peso=\"[0-9]*\"/data-peso=\"$(wc -c < "$sale/tiza_bg.wasm" | tr -d ' ')\"/" "$sale/index.html"

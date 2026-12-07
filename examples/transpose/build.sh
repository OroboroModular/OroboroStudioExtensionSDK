#!/bin/sh
# Builds the example into package/ (manifest.json and extension.wasm).
# Needs Rust with the WebAssembly target: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
mkdir -p package
cp target/wasm32-unknown-unknown/release/transpose_extension.wasm package/extension.wasm
cp manifest.json package/manifest.json
ls -l package

#!/bin/sh
# Makes the page in playground/dist. Needs: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")"
RUSTFLAGS="-C link-arg=-zstack-size=8388608 -C strip=symbols" cargo build --release --target wasm32-unknown-unknown
rm -rf dist && mkdir dist
cp -R site/. dist/
cp ../languages/fr.txt dist/fr.txt
cp ../assets/logo.svg dist/logo.svg
cp ../editors/vscode/icon.svg dist/icon.svg
cp target/wasm32-unknown-unknown/release/colibri_playground.wasm dist/colibri.wasm
cp -R ../blocks dist/blocks

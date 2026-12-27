#!/bin/sh
# Makes the page in playground/dist. Needs: rustup target add wasm32-unknown-unknown, and Zig for the games
set -e
cd "$(dirname "$0")"
RUSTFLAGS="-C link-arg=-zstack-size=8388608 -C strip=symbols" cargo build --release --target wasm32-unknown-unknown
rm -rf dist && mkdir -p dist/play
cp -R site/. dist/
cp ../languages/fr.txt dist/fr.txt
cp ../assets/logo.svg ../assets/nectar.png ../assets/calculator.png dist/
cp ../editors/vscode/icon.svg dist/icon.svg
cp target/wasm32-unknown-unknown/release/colibri_playground.wasm dist/colibri.wasm
cp -R ../blocks dist/blocks
cp ../runtime/web.js ../runtime/window.js dist/
(cd .. && cargo build --release)
"${COLIBRI_ZIG:-zig}" cc -target wasm32-wasi -mexec-model=reactor -Os -w -s -fno-strict-aliasing -mllvm -wasm-enable-sjlj -mexception-handling game.c -o dist/game.wasm
for game in flappy calculator nectar/nectar; do
    ../target/release/coli build --web "../examples/$game.coli" -o "dist/play/$(basename $game)"
done

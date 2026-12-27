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
(cd .. && cargo build --release)
for game in flappy calculator nectar/nectar; do
    ../target/release/coli build --web "../examples/$game.coli" -o "dist/play/$(basename $game)"
done

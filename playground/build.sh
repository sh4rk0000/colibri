#!/bin/sh
# Makes the page in playground/dist. Needs: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")"
RUSTFLAGS="-C link-arg=-zstack-size=8388608 -C strip=symbols" cargo build --release --target wasm32-unknown-unknown
rm -rf dist && mkdir dist
cp -R site/. dist/
cp ../languages/fr.txt dist/fr.txt
# the official packages, for the page of the packages: [{name, text}]
python3 -c 'import glob, json; print(json.dumps([{"name": f.split("/")[2], "text": open(f, encoding="utf-8").read()} for f in sorted(glob.glob("../packages/*/*.coli"))]))' > dist/packages/official.json
cp ../assets/logo.svg dist/logo.svg
cp ../editors/vscode/icon.svg dist/icon.svg
cp target/wasm32-unknown-unknown/release/colibri_playground.wasm dist/colibri.wasm

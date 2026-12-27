# Gets Zig for one system, checks it and puts it in toolchain/zig, or in another folder there:
#   bash .github/zig.sh x86_64-linux zig-here
set -e
version=0.17.1
ext=tar.xz; [ "$RUNNER_OS" = Windows ] && ext=zip
file="zig-$1-$version.$ext"
curl -sSfL --retry 5 https://ziglang.org/download/index.json -o index.json
curl -sSfL --retry 5 "https://ziglang.org/download/$version/$file" -o "$file"
py=python3; command -v python3 > /dev/null || py=python
want=$($py -c "import json; print(json.load(open('index.json'))['$version']['$1']['shasum'])" | tr -d '\r')
echo "$want  $file" > sum.txt
if command -v sha256sum > /dev/null; then sha256sum -c sum.txt; else shasum -a 256 -c sum.txt; fi
mkdir -p toolchain
if [ "$ext" = zip ]; then 7z x "$file" -otoolchain > /dev/null; else tar -xJf "$file" -C toolchain; fi
mv "toolchain/zig-$1-$version" "toolchain/${2:-zig}"
rm "$file" index.json sum.txt

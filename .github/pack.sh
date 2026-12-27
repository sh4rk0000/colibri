# Makes a download, ready to use, from target/<target>/release and toolchain/zig:
#   bash .github/pack.sh linux x86_64-unknown-linux-musl
set -e
temp=${RUNNER_TEMP:-$(mktemp -d)}/pack
rm -rf colibri "$temp" && mkdir -p colibri "$temp/home"
cp "target/$2/release/coli"* colibri/ && rm -f colibri/*.d colibri/*.pdb
cp -r examples GUIDE.md GUIDE.fr.md LICENSE toolchain/zig colibri/

# as somebody who just installed it: nothing of this computer, and no other compiler
alone() { env -u COLIBRI_CACHE COLIBRI_ZIG="$zig" HOME="$temp/home" XDG_CACHE_HOME="$temp/home" LOCALAPPDATA="$temp/home" "$@"; }

# Zig prepares its C libraries for every system, which takes minutes: here, once for all
zig=$PWD/colibri/zig/zig; [ "$RUNNER_OS" = Windows ] && zig=$zig.exe
alone ./colibri/coli build examples/hello.coli -o "$temp/hello"
alone ./colibri/coli build --web examples/hello.coli -o "$temp/hello"
mv "$(find "$temp/home" -type d -path '*colibri/zig')" colibri/zig/ready
rm -rf colibri/zig/ready/z colibri/zig/ready/tmp "$temp/home" # not needed any more
mkdir "$temp/home"

# the packed copy works far from the sources (Apple chips can start the Intel one), and at once
cp -r colibri "$temp/try" && cd "$temp/try"
zig=$PWD/zig/zig; [ "$RUNNER_OS" = Windows ] && zig=$zig.exe
start=$SECONDS
alone ./coli run examples/game.coli
alone ./coli build examples/hello.coli -o "$temp/again"
alone ./coli build --web examples/hello.coli -o "$temp/again"
took=$((SECONDS - start))
echo "the first run and the first build took $took seconds"
if [ "$took" -gt 45 ]; then echo "the prepared libraries are not used"; exit 1; fi
# Alpine has no glibc: only a static program starts there
if [ "$RUNNER_OS" = Linux ]; then
    docker run --rm -v "$temp/try:/colibri" alpine sh -ec "/colibri/coli version; /colibri/coli run /colibri/examples/game.coli"
fi
cd - > /dev/null

if [ "$RUNNER_OS" = Windows ]; then 7z a "colibri-$1.zip" colibri > /dev/null
else tar -cJf "colibri-$1.tar.xz" colibri; fi

# Makes a download, ready to use, from target/<target>/release and toolchain/zig:
#   bash .github/pack.sh linux x86_64-unknown-linux-musl
set -e
temp=${RUNNER_TEMP:-$(mktemp -d)}/pack
rm -rf colibri "$temp" && mkdir -p colibri "$temp/home"
cp "target/$2/release/coli"* colibri/ && rm -f colibri/*.d colibri/*.pdb
cp -r examples GUIDE.md GUIDE.fr.md LICENSE LICENSES.txt toolchain/zig colibri/

# as somebody who just installed it: nothing of this computer, and no other compiler
alone() { env -u COLIBRI_CACHE COLIBRI_LANG=en COLIBRI_ZIG="$zig" HOME="$temp/home" XDG_CACHE_HOME="$temp/home" LOCALAPPDATA="$temp/home" "$@"; }

# Zig prepares its C libraries for every system, which takes minutes: here, once for all
zig=$PWD/colibri/zig/zig; [ "$RUNNER_OS" = Windows ] && zig=$zig.exe
coli=./colibri/coli
# The pack of a Mac made on Linux: its programs don't start here, so those of this computer prepare the
# same libraries (what Zig prepares doesn't depend on where it runs), and nothing can be tried here.
if [ -d toolchain/zig-here ]; then
    zig=$PWD/toolchain/zig-here/zig coli=target/release/coli
    python3 .github/signed.py colibri/coli
fi
alone "$coli" build examples/hello.coli -o "$temp/hello"
alone "$coli" build --web examples/hello.coli -o "$temp/hello"
mv "$(find "$temp/home" -type d -path '*colibri/zig')" colibri/zig/ready
rm -rf colibri/zig/ready/z colibri/zig/ready/tmp "$temp/home" # not needed any more
mkdir "$temp/home"
if [ -d toolchain/zig-here ]; then
    tar -cJf "colibri-$1.tar.xz" colibri
    exit
fi

# the packed copy works far from the sources (Apple chips can start the Intel one), and at once
cp -r colibri "$temp/try" && cd "$temp/try"
zig=$PWD/zig/zig; [ "$RUNNER_OS" = Windows ] && zig=$zig.exe
cp -r zig/ready/h "$temp/lists" && touch "$temp/mark" && sleep 2
start=$SECONDS
alone ./coli run examples/game.coli
echo "the first run took $((SECONDS - start)) seconds"
start=$SECONDS
alone ./coli build examples/hello.coli -o "$temp/again"
alone ./coli build --web examples/flappy.coli -o "$temp/again"
echo "the first build took $((SECONDS - start)) seconds"
again=$(find zig/ready/o -type f -newer "$temp/mark" | wc -l)
if [ "$again" -gt 0 ]; then
    echo "Zig prepared $again files again. Some of them:"
    find zig/ready/o -type f -newer "$temp/mark" | sed 's/.*\///' | sort | uniq -c | sort -rn | head -8
    # new lists: the way of calling Zig changed. The same lists: see the size, inode and date in them (src/ready.rs)
    ls zig/ready/h > "$temp/after"
    echo "$(ls "$temp/lists" | comm -13 - "$temp/after" | wc -l) new lists, for example:"
    for l in $(ls "$temp/lists" | comm -13 - "$temp/after" | head -2); do tr -c '[:print:]' ' ' < "zig/ready/h/$l" | tr -s ' ' | cut -c1-250; done
    l=$(grep -l "musl.src.string.memcpy.c" "$temp/lists"/* | head -1)
    for f in "$l" "zig/ready/h/$(basename "$l")"; do od -A n -t x1 "$f" | head -6; done
    stat -c '%n: size %s, inode %i, date %.9Y' zig/lib/libc/musl/src/string/memcpy.c || true # not on a Mac
    exit 1
fi
# the pages work too: GitHub has Node everywhere
alone ./coli build --web examples/hello.coli -o "$temp/hello"
for page in again hello; do
    said=$(node "$OLDPWD/tests/page.js" "$temp/$page.html" 3)
    echo "$page.html: $said"
    case $said in *ERROR*|*BROKEN*) exit 1 ;; esac
done
[ -n "$said" ] # hello says something
# Alpine has no glibc: only a static program starts there
if [ "$RUNNER_OS" = Linux ]; then
    docker run --rm -v "$temp/try:/colibri" alpine sh -ec "/colibri/coli version; /colibri/coli run /colibri/examples/game.coli"
fi
cd - > /dev/null

if [ "$RUNNER_OS" = Windows ]; then 7z a "colibri-$1.zip" colibri > /dev/null
else tar -cJf "colibri-$1.tar.xz" colibri; fi

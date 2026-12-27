#!/bin/sh
# Links `coli` for a Mac on another system: cargo calls it, see pack in release.yml. Zig has what a Mac
# needs, and its linker signs the program ("ad hoc"): without that, an Apple chip refuses to start it.
case " $* " in
    *" -arch arm64 "*) target=aarch64-macos.11.0 ;;
    *) target=x86_64-macos.10.12 ;;
esac
exec "$(dirname "$0")/../toolchain/zig-here/zig" cc -target $target -s "$@"

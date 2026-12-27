**Colibri** is a tiny, easy language that compiles to small native programs for Windows, Linux and Mac.

| Your computer | File |
|:--|:--|
| Windows | `colibri-windows.zip` |
| Linux | `colibri-linux.tar.xz` |
| Linux on ARM (Raspberry Pi, 64-bit) | `colibri-linux-arm.tar.xz` |
| Mac with an Apple chip | `colibri-mac.tar.xz` |

Unpack it, open a terminal in the `colibri` folder and run your first program:

```sh
./coli run examples/guess.coli
```

Everything is inside, there is nothing else to install. The files are big because they contain [Zig](https://ziglang.org), which writes the programs for every system. The programs you make stay small.

On a Mac, get it with the command of the [README](https://github.com/sh4rk0000/colibri#start): the files are not signed by Apple, so macOS blocks the ones that come from a browser.

New here? Read the [guide](https://github.com/sh4rk0000/colibri/blob/main/GUIDE.md) ([en français](https://github.com/sh4rk0000/colibri/blob/main/GUIDE.fr.md)).

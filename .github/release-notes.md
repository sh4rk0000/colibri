**Colibri** is a tiny, easy language that compiles to small native programs for Windows, Linux and Mac.

## What is new in 0.4

- **[Blockibri](https://sh4rk0000.github.io/colibri/blocks/)**: move blocks, and they become a real Colibri program. In your browser without installing anything, games included, or on your computer with `coli blocks`.
- **`coli build --web game.coli`** makes one web page that plays your game or your program in any recent browser, on phones too. [Some games to try](https://sh4rk0000.github.io/colibri/games.html).
- **`coli find`** and [the page Packages](https://sh4rk0000.github.io/colibri/packages/) show the packages of everybody. Six new official ones: `dates`, `pattern`, `terminal`, `luck`, `markdown`, `tiles`.
- **`web.serve`** also takes the files that visitors send (`page.file("photo").save(...)`), and **`web.serve_https`** makes the same site with https. Try [`examples/photos.coli`](https://github.com/sh4rk0000/colibri/blob/main/examples/photos.coli).
- **See what your program does.** `coli watch` starts your program again each time you save, `coli step` shows it line by line with its variables, even backwards, and `coli speed` tells you which line is slow.
- **Faster games.** On a Mac and in a web page, your games are drawn by the graphics card, with nothing to install and nothing to change: 5,000 moving pictures at 60 images per second, and real 3D with `game.triangles`. Elsewhere, all the cores of the processor draw them.
- **Functions are values:** give a function to another one, keep it in a list or a map, and choose with `match`: no new signs to learn, and no speed lost. `pass` is a line that does nothing yet.
- **Faster small things.** Points, vectors and colors cost nothing to make: a small thing made of numbers that only one place knows never goes through the memory.
- **English everywhere, French when you ask for it:** Colibri doesn't follow the language of your computer any more. Put `COLIBRI_LANG=fr` in front of a command, choose Français in the menu of a page, or use the setting `colibri.language` of VS Code.
- **[The page to try Colibri](https://sh4rk0000.github.io/colibri/)** now runs games and windows too.

## Install

**Mac and Linux**, in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
```

**Windows**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
```

Open a new terminal, and make your first program with `coli new hello`. The same command updates an older version, and `coli uninstall` removes everything.

## Without the installer

| Your computer | File |
|:--|:--|
| Windows | `colibri-windows.zip` |
| Linux | `colibri-linux.tar.xz` |
| Linux on ARM (Raspberry Pi, 64-bit) | `colibri-linux-arm.tar.xz` |
| Mac with an Apple chip | `colibri-mac.tar.xz` |
| Mac with an Intel chip | `colibri-mac-intel.tar.xz` |

The Linux ones start on every Linux, old or new.

Unpack it, open a terminal in the `colibri` folder and run your first program:

```sh
./coli run examples/guess.coli
```

Everything is inside, there is nothing else to install. The files are big because they contain [Zig](https://ziglang.org), which writes the programs for every system. The programs you make stay small.

On a Mac, prefer the installer: the files are not signed by Apple, so macOS blocks the ones that come from a browser. `SHA256SUMS` has the sum of each file.

**VS Code:** get `colibri-vscode.vsix`, then in VS Code: Extensions, the `…` menu, **Install from VSIX**.

New here? Read the [guide](https://github.com/sh4rk0000/colibri/blob/main/GUIDE.md) ([en français](https://github.com/sh4rk0000/colibri/blob/main/GUIDE.fr.md)).

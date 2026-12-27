**Colibri** is a small, easy language for servers, APIs, network tools and data programs, that become one small native file. It also makes windows, games and web pages.

## What is new in 0.4

- **Servers and APIs:** `web.serve_https` makes a site with https, and `web.serve` takes the files that visitors send. [A real API in 25 lines](https://github.com/sh4rk0000/colibri#a-real-api), with how to put it on a Linux server, and [a photo album](https://github.com/sh4rk0000/colibri/blob/main/examples/photos.coli).
- **Functions are values:** give a function to another one, keep it in a list or a map. `match` chooses between several cases, and `pass` is a line that does nothing.
- **See what your program does:** `coli watch` starts it again each time you save, servers included, `coli speed` tells you which line is slow, and `coli step` shows it line by line with its variables, even backwards.
- **Faster small things:** points, vectors and colors cost almost nothing to make.
- **Packages:** `coli find` looks for them, and [the page Packages](https://sh4rk0000.github.io/colibri/packages/) shows what is inside. Six new official ones: `dates`, `pattern`, `terminal`, `luck`, `markdown`, `tiles`.
- **Programs in a web page:** `coli build --web game.coli` makes one file that works in any recent browser, on phones too. [Some games to try](https://sh4rk0000.github.io/colibri/games.html). [The page to try Colibri](https://sh4rk0000.github.io/colibri/) runs games and windows too.
- **[Blockibri](https://sh4rk0000.github.io/colibri/blocks/):** move blocks, and they become a real Colibri program, games included. In your browser with nothing to install, or on your computer with `coli blocks`.
- **Faster games, and 3D:** on a Mac and in a web page, the graphics card draws your games, with nothing to change in them. On Windows and Linux, all the cores of the processor do. `game.triangles` is there for 3D.
- **English everywhere, other languages when you ask:** Colibri doesn't follow the language of your computer any more. For French, put `COLIBRI_LANG=fr` in front of a command, choose Français in the menu of a page, or in the setting `colibri.language` of VS Code.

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

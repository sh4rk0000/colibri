**Colibri** is a tiny, easy language that compiles to small native programs for Windows, Linux and Mac.

## What is new in 0.3

- **One command installs it**, then `coli new`, `coli tidy`, `coli update`. The first `coli build` takes seconds, not half a minute.
- **Windows and buttons** with `ui`, and **games** with `game`: pictures, music, gamepads, full screen. [Nectar](https://github.com/sh4rk0000/colibri/tree/main/examples/nectar) is a whole 3D game, with its 3D engine.
- **Web sites** with `web.serve`, pages and services of the Internet with `web` and `json`, **TCP and UDP** with `net`.
- **`store`** keeps scores, texts or whole things between two runs.
- **`parallel`** uses every core of the computer.
- **Packages:** `coli add table`, or `coli add user/project` from GitHub.
- **Mistakes explained in French** too, and an **extension for VS Code**: Run button, mistakes while you type, suggestions.
- **Faster:** on an Apple M4, 8 of our 11 test programs finish before their Rust version ([the numbers](https://github.com/sh4rk0000/colibri#speed)).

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

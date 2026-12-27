<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
  <img alt="Colibri. Easy to write. Fast to run." src="assets/hero-light.svg" width="860">
</picture>

A tiny programming language that compiles to small native programs for Windows, Linux and Mac.

[![Tests](../../actions/workflows/test.yml/badge.svg)](../../actions/workflows/test.yml)
[![Version](https://img.shields.io/github/v/release/sh4rk0000/colibri?style=flat&label=version&color=00a888)](../../releases/latest)
![Windows, Linux, Mac](https://img.shields.io/badge/makes-Windows%20%C2%B7%20Linux%20%C2%B7%20Mac-00a888?style=flat)
[![MIT license](https://img.shields.io/badge/license-MIT-00a888?style=flat)](LICENSE)

[**Try it in your browser**](https://sh4rk0000.github.io/colibri/) · [**Start**](#start) · [**Tour**](#a-one-minute-tour) · [**Blockibri**](https://sh4rk0000.github.io/colibri/blocks/) · [**Packages**](#packages) · [**Speed**](#speed) · [**Guide**](GUIDE.md) · [**README en français**](README.fr.md) · [**Guide en français**](GUIDE.fr.md)

</div>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/code-dark.svg">
  <img alt="A short Colibri program, its result, and the five programs made by coli build" src="assets/code-light.svg" width="100%">
</picture>

<br><br>

<table>
<tr>
<td width="50%" valign="top">

### 🪶 Easy

No types to write, no `:`, no `self.`, no null. The whole language fits on [one page](GUIDE.md).

</td>
<td width="50%" valign="top">

### ⚡ Fast

The compiler works out every type, then LLVM optimizes. As fast as Rust on most small programs, and [8 to 260 times faster than Python](#speed).

</td>
</tr>
<tr>
<td valign="top">

### 🛟 Safe

Most mistakes are found before the program runs. While it runs, a bad position or a number that is too big gives a clear message, not a wrong result.

</td>
<td valign="top">

### 📦 Alone

`coli build` makes one file per system, around 100 KB for a small program. Nothing to install on the other side.

</td>
</tr>
</table>

> [!NOTE]
> Colibri is young. It is great for small tools and for learning, and the language may still change. Something odd? [Tell us](../../issues).

## Start

**Never programmed? [Blockibri](https://sh4rk0000.github.io/colibri/blocks/)**: move blocks, and they become a real Colibri program that you see growing next to them. On your computer, `coli blocks` also runs games and makes programs for Windows, Linux and Mac.

**Mac and Linux**, in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
```

**Windows**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
```

Then open a new terminal and make your first program:

```sh
coli new hello
```

| Command | What it does |
|:--|:--|
| `coli new hello` | makes a folder with a first program |
| `coli run game.coli` | runs the program |
| `coli watch game.coli` | the same, and starts it again each time you save |
| `coli step game.coli` | shows it line by line, with its variables |
| `coli speed game.coli` | says which lines take the time |
| `coli build game.coli` | makes the Windows, Linux and Mac programs |
| `coli build --web game.coli` | makes a web page that plays it |
| `coli blocks` | opens Blockibri |
| `coli check game.coli` | looks for mistakes without running |
| `coli tidy game.coli` | puts the spaces in order |
| `coli find game` | looks for a [package](#packages) |
| `coli add table` | gets it |
| `coli update` | gets the newest Colibri |

`coli build --web game.coli` makes one web page that plays your game in any recent browser: put it on GitHub Pages or itch.io, or just send the file. [Some games to try](https://sh4rk0000.github.io/colibri/games.html).

`coli watch` starts your program again each time you save, `coli step` shows it line by line with its variables, even backwards, and `coli speed` tells you which line is slow.

The first `coli run` or `coli build` takes a few seconds, the next ones less than one.

**VS Code:** the extension in [`editors/vscode`](editors/vscode) adds a Run button (F5), underlines mistakes while you type, and suggests functions with examples. Download [colibri-vscode.vsix](../../releases/latest/download/colibri-vscode.vsix), then choose **Install from VSIX** in the `…` menu of the extensions.

Colibri speaks English. It knows French too: put `COLIBRI_LANG=fr` in front of a command, or choose it in the menu of a page. [One text file](languages/fr.txt) is enough to add your language.

<details>
<summary><b>Without the installer</b></summary>
<br>

Download the file for [Windows](../../releases/latest/download/colibri-windows.zip), [Linux](../../releases/latest/download/colibri-linux.tar.xz), [Linux on ARM](../../releases/latest/download/colibri-linux-arm.tar.xz), [Mac](../../releases/latest/download/colibri-mac.tar.xz) or [Mac with an Intel chip](../../releases/latest/download/colibri-mac-intel.tar.xz), unpack it, and open a terminal in the `colibri` folder.

Then `./coli run examples/guess.coli` starts a first game. Everything is inside. To type `coli` from any folder, add this one to your `PATH`.

</details>

<details>
<summary><b>Build Colibri yourself</b></summary>
<br>

You need [Rust](https://rustup.rs) 1.87 or newer and [Zig 0.17](https://ziglang.org/download/) in your `PATH`. Then `cargo build --release` makes `target/release/coli`.

</details>

## A one-minute tour

```python coli
name = "Ada"
print("Hello {name}, 2 + 2 = {2 + 2}")

for i in 1 to 3                      # 1, 2 and 3
    print(i)

fruits = ["kiwi", "apple"]           # lists
fruits.add("banana")
fruits.sort()
print(fruits, fruits[0], fruits[-1])

ages = {"bob": 12, "zoe": 30}        # maps
for who, age in ages
    if age >= 18
        print("{who} is an adult")

func double(x)                       # works with numbers, texts, lists...
    return x * 2
print(double(21), double("ha"))
print([double(i) for i in 1 to 5 if i != 3])

try
    print(100 / number("zero"))
catch error                          # nothing crashes
    print(color("Oops: {error}", "red"))
```

**Everything is included**

```python
import web
import json
import net
import store
import game

page = web.get("https://example.com")                       # the Internet
name = json.read(page).text("user.name")                    # JSON
site = web.serve(8000)                                      # your own web site
scores = store.open("scores.db")                            # what stays between two runs
server = net.server(4000)                                   # TCP and UDP, server and client
game.open("My game", 800, 600)                              # a window, to draw and to play
pages = parallel [web.get(a) for a in addresses]            # on every core of the computer
```

<p align="center">
<a href="examples/nectar/nectar.coli"><img src="assets/nectar.png" height="320" alt="A hummingbird made of triangles flies over a river, between flowers, trees and mountains"></a>
<a href="examples/calculator.coli"><img src="assets/calculator.png" height="320" alt="A calculator with dark buttons"></a>
<br>
<sub>Both are plain Colibri: a 3D game with <a href="examples/nectar/engine.coli">its own 3D engine</a>, and a calculator in 60 lines. Everything you see is computed by the program.</sub>
</p>

- **`game`** has pictures, animations, music, gamepads and full screen. Play [Nectar](examples/nectar/nectar.coli), the 3D one, or [a smaller game](examples/flappy.coli) to learn from.
- On a Mac and in a web page, your games are drawn by the graphics card, with nothing to install and nothing to change: 5,000 moving pictures at 60 images per second, and real 3D with `game.triangles`. Elsewhere, all the cores of the processor draw them.
- **`ui`** makes windows with buttons, fields, lists and sliders in a few lines, like [the calculator](examples/calculator.coli).
- **`web.serve`** makes a web site in five lines, and **`store`** keeps scores, texts or whole things between two runs: nothing to install, no database. Together they make [a guest book](examples/site.coli).
- **Functions are values.** Give a function to another one, keep it in a list or a map, and choose with `match`: no new signs to learn, and no speed lost.
- **`web.serve`** also takes the files that visitors send (`page.file("photo").save(...)`), and **`web.serve_https`** makes the same site with https: [a photo album](examples/photos.coli).

Use every core with one word: `parallel`. Starting it costs a few millionths of a second, so even a game can do it in every picture.

[A chat](examples/chat.coli), [the weather](examples/weather.coli) and more are in the [examples](examples). Each one becomes a small program for Windows, Linux and Mac.

**The same thing, with less around it**

<table>
<tr><th align="left">Colibri</th><th align="left">Python</th></tr>
<tr><td valign="top">

```python coli
thing Dog
    name = "Rex"
    age = 1

    func birthday()
        age += 1

rex = Dog(age = 4)
rex.birthday()
print("{rex.name} is {rex.age}")
```

</td><td valign="top">

```python
class Dog:
    def __init__(self, name="Rex", age=1):
        self.name = name
        self.age = age

    def birthday(self):
        self.age += 1

rex = Dog(age=4)
rex.birthday()
print(f"{rex.name} is {rex.age}")
```

</td></tr>
</table>

**Errors that help**

```text
Error in game.coli, line 2: `nmae` doesn't exist

  2 | print(nmae)
    |       ^
Hint: did you mean `name`?
```

```text
Error in game.coli, line 2: `age` is a number, it can't become a text

  2 | age = "twelve"
    |       ^
Hint: use another name for the new value
```

## Packages

```sh
coli add table
```

```python
import table

table.show([["Zoe", "12"], ["Max", "7.5"]], "name, points")
```

```text
┌──────┬────────┐
│ name │ points │
├──────┼────────┤
│ Zoe  │     12 │
│ Max  │    7.5 │
└──────┴────────┘
```

`coli find game` looks for packages, and [the page Packages](https://sh4rk0000.github.io/colibri/packages/) shows them all with their functions and their source: dates, menus, dice, tile maps, Markdown... To share yours, give your GitHub project the topic `colibri-package`.

## Speed

Out of eleven small programs, eight are faster in Colibri than in Rust, one takes the same time, and two are slower: `image` (1.1 times) and `nbody` (1.4 times). And Colibri always checks that whole numbers don't overflow.

Points, vectors and colors cost nothing to make: a small thing made of numbers that only one place knows never goes through the memory.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/speed-dark.svg">
  <img alt="Time of eleven programs in Colibri and Rust. The numbers are in the table below." src="assets/speed-light.svg" width="100%">
</picture>

<details>
<summary><b>The numbers, and how they were measured</b></summary>
<br>

| Seconds | Colibri | Rust 1.100 | Rust, overflow checks on | Python 3.9 |
|:--|--:|--:|--:|--:|
| matrix | **0.053** | 0.105 | 0.105 | 13.9 |
| sort | **0.057** | 0.105 | 0.108 | 2.9 |
| fib | **0.115** | 0.168 | 0.217 | 13.9 |
| chains | **0.076** | 0.105 | 0.105 | 0.7 |
| words | **0.197** | 0.270 | 0.270 | 1.5 |
| people | **0.041** | 0.051 | 0.051 | 1.3 |
| letters | **0.134** | 0.152 | 0.156 | 4.8 |
| sieve | **0.025** | 0.027 | 0.035 | 2.9 |
| trees | **0.090** | **0.090** | 0.090 | 11.9 |
| image | 0.067 | **0.059** | 0.077 | 13.4 |
| nbody | 0.176 | **0.123** | 0.124 | 30.3 |

Apple M4, best of 10 runs (2 for Python), Rust with `opt-level=3`. The [three versions](bench) use the same algorithm and are written simply: an expert could make some of the Rust ones faster. Rust doesn't check overflows by default, so its time with the checks is there too. Try it with `python3 bench/run.py`.

All this uses one core. With [`parallel`](GUIDE.md#use-every-core-of-the-computer), counting prime numbers went 4.9 times faster on the same computer (4 fast cores, 6 slow ones).

</details>

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-dark.svg">
  <img alt="Your code is read, its types are worked out, it becomes C, then Zig and LLVM make the Windows, Linux and Mac programs." src="assets/how-light.svg" width="100%">
</picture>

Each function is compiled once per kind of value it receives, so nothing is guessed while the program runs. Memory is cleaned automatically by a small garbage collector.

<details>
<summary><b>How it is tested</b></summary>
<br>

- `cargo test` runs the programs of [`tests/`](tests), including every example of the guides, then runs them again in a torture mode where memory is cleaned all the time.
- `python3 tests/fuzz.py` breaks programs at random to look for crashes, and compares random programs with Python.
- `python3 tests/cross.py` checks that programs built on one system work on the others.

</details>

## Next

- [x] Lists, maps, things, files, maths, random
- [x] Windows, Linux and Mac programs from one computer
- [x] Catching errors, programs in several files, folders
- [x] VS Code: a Run button, mistakes while you type, suggestions
- [x] One command to install, without Rust or Zig
- [x] `coli tidy` puts a program in order
- [x] Mistakes explained in French too
- [x] Packages: get and `import` what others made
- [x] Loops that use every core of the processor
- [x] [A page to try it in the browser](https://sh4rk0000.github.io/colibri/)
- [x] The Internet, JSON, TCP and UDP
- [x] Your own web site, and `store` to keep things between two runs
- [x] Windows, drawing and games, even in 3D
- [x] Buttons, fields and lists with `ui`
- [x] Programs and games in a web page
- [x] Blockibri: make programs by moving blocks
- [x] `coli watch`, `coli step` and `coli speed`
- [x] `coli find`, and a page with all the packages
- [x] Your own web site with https, and files sent by visitors
- [ ] Colibri in the store of VS Code

Ideas and bug reports are welcome in the [issues](../../issues). A good report has the `.coli` file and what you expected.

<div align="center">
<br>
<img src="assets/logo.svg" width="72" alt="">
<br>
<sub><a href="LICENSE">MIT license</a></sub>
</div>

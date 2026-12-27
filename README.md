<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
  <img alt="Colibri. Easy to write. Fast to run." src="assets/hero-light.svg" width="860">
</picture>

A small language for servers, APIs, network tools and data programs, that become one small native file.<br>
It also makes windows, games and web pages. For Linux, Windows and Mac.

[![Tests](../../actions/workflows/test.yml/badge.svg)](../../actions/workflows/test.yml)
[![Version](https://img.shields.io/github/v/release/sh4rk0000/colibri?style=flat&label=version&color=00a888)](../../releases/latest)
![Windows, Linux, Mac](https://img.shields.io/badge/makes-Windows%20%C2%B7%20Linux%20%C2%B7%20Mac-00a888?style=flat)
[![MIT license](https://img.shields.io/badge/license-MIT-00a888?style=flat)](LICENSE)

[**Try it in your browser**](https://sh4rk0000.github.io/colibri/) · [**Start**](#start) · [**A server**](#a-real-api) · [**Tour**](#a-one-minute-tour) · [**Packages**](#packages) · [**Speed**](#speed) · [**Guide**](GUIDE.md) · [**README en français**](README.fr.md) · [**Guide en français**](GUIDE.fr.md)

</div>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/code-dark.svg">
  <img alt="A web server of ten lines, its answers, and the five programs made by coli build" src="assets/code-light.svg" width="100%">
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

`coli build` makes one file per system: around 100 KB for a small program, 200 KB for the server below. Nothing to install on the other side.

</td>
</tr>
</table>

> [!NOTE]
> Colibri is young. It is good for small services, for tools and for learning, and the language may still change: see [what a server doesn't have yet](#what-a-server-doesnt-have-yet). Something odd? [Tell us](../../issues).

## Start

**Mac and Linux**, in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
```

**Windows**, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
```

Then open a new terminal: `coli new hello` makes a first program.

## A real API

This one keeps notes. Write it in `app.coli`, or take [`examples/api.coli`](examples/api.coli):

```python
import json
import store
import web

thing Note
    id = 0
    text = ""

notes = store.open("notes.db")
site = web.serve(8000)
print("Listening on {site.address}")

repeat
    page = site.next()
    try
        if page.path == "/notes" and page.method == "POST"
            id = len(notes.names()) + 1
            note = Note(id, json.read(page.body).text("text"))
            notes.set("/notes/{id}", note)
            page.json(note, 201)
        elif page.path == "/notes" and page.method == "GET"
            page.json([notes.get(name, Note()) for name in notes.names()])
        elif notes.has(page.path) and page.method == "GET"
            page.json(notes.get(page.path, Note()))
        else
            page.json({"error": "there is no {page.method} {page.path}"}, 404)
    catch error                          # what the visitor sent is not right
        page.json({"error": error}, 400)
```

`coli watch app.coli` runs it, and starts it again each time you save. Then ask it something:

```console
$ curl localhost:8000/notes -d '{"text": "Buy milk"}'
{"id": 1, "text": "Buy milk"}
$ curl localhost:8000/notes
[{"id": 1, "text": "Buy milk"}]
$ curl localhost:8000/notes/1
{"id": 1, "text": "Buy milk"}
$ curl localhost:8000/notes/2
{"error": "there is no GET /notes/2"}
```

A broken request gets an answer 400 that says why, and the notes are still there after a restart, or a crash.

### Put it on a server

Make the program for Linux on your own computer, and copy this one file. The server needs nothing else: no Colibri, no libraries.

```sh
coli build --linux app.coli
scp app-linux you@example.com:
```

(`app-linux-arm` is for the servers with an ARM processor.) On the server, put it in its place with `sudo install app-linux /usr/local/bin/app`, and write this in `/etc/systemd/system/app.service`:

```ini
[Unit]
Description=My API
After=network.target

[Service]
ExecStart=/usr/local/bin/app
DynamicUser=yes
StateDirectory=app
WorkingDirectory=/var/lib/app
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

`sudo systemctl enable --now app` starts it, now and each time the server starts. It has its own user, not root, and its files are in `/var/lib/app`.

`web.serve(8000)` only answers its own computer. To open it to the world with a name and https, the simplest is to put [Caddy](https://caddyserver.com) in front, or use `web.serve_https`: [the guide](GUIDE.md#https) shows both.

### What a server doesn't have yet

- No SQL database: `store` keeps values in one file, for one program at a time.
- No websockets. No HTTP/2 either, but a server like Caddy in front can speak it for you.
- One request after the other: many visitors can be connected at once, but a page that computes for a long time makes the others wait.
- Nothing to hash passwords or to sign sessions, so no accounts yet. And `random` is not made for secrets.

It is right for small services, tools for a team and prototypes. For something big, or before it handles money, health or many people's data, have it looked at by an expert.

## What is included

Everything here comes with Colibri: there is nothing to add.

```python
import web
import json
import store
import net

site = web.serve(8000)                                      # your own site or API
page = web.get("https://example.com/user")                  # ask another one
name = json.read(page).text("user.name")                    # JSON
kept = store.open("app.db")                                 # what stays between two runs
server = net.server(4000)                                   # TCP and UDP, server and client
pages = parallel [web.get(a) for a in addresses]            # on every core of the computer
```

- **`web.serve`** answers JSON, texts, pages and the files of a folder. It reads forms, cookies and the files that visitors send: [a photo album](examples/photos.coli). **`web.serve_https`** does the same with https.
- **`web.get`** and `web.post` ask other sites, with the program `curl`, that Windows, Mac and most Linux systems have.
- **`store`** keeps numbers, texts, lists or whole things in a file, that a crash doesn't break: [a guest book](examples/site.coli).
- **`net`** speaks TCP and UDP, as a server or a client: [a chat](examples/chat.coli).
- **`parallel`** shares a loop between all the cores. Starting it costs a few millionths of a second.
- **Files and texts** are part of the language, and `csv`, `dates`, `stats` or `table` are [one command away](#packages).
- **Functions are values.** Give a function to another one, keep it in a list or a map, and choose with `match`: no new signs to learn.

## Commands

| Command | What it does |
|:--|:--|
| `coli new app` | makes a folder with a first program |
| `coli run app.coli` | runs the program |
| `coli watch app.coli` | runs it, and starts it again each time you save |
| `coli step app.coli` | shows it line by line with its variables, even backwards |
| `coli speed app.coli` | says which lines take the time |
| `coli build app.coli` | makes the Windows, Linux and Mac programs |
| The first `coli run` or `coli build` takes a few seconds, the next ones less than one.

**VS Code:** the extension in [`editors/vscode`](editors/vscode) adds a Run button (F5), underlines mistakes while you type, suggests functions with examples, and goes through a program line by line. Download [colibri-vscode.vsix](../../releases/latest/download/colibri-vscode.vsix), then choose **Install from VSIX** in the `…` menu of the extensions.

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
Error in app.coli, line 2: `nmae` doesn't exist

  2 | print(nmae)
    |       ^
Hint: did you mean `name`?
```

```text
Error in app.coli, line 2: `age` is a number, it can't become a text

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

`coli find csv` looks for packages, and [the page Packages](https://sh4rk0000.github.io/colibri/packages/) shows them all with their functions and their source: spreadsheets, dates, Markdown, charts, menus... To share yours, give your GitHub project the topic `colibri-package`.

## Speed

Out of eleven small programs, eight are faster in Colibri than in Rust, one takes the same time, and two are slower: `image` (1.1 times) and `nbody` (1.4 times). And Colibri always checks that whole numbers don't overflow.

Points, vectors and colors cost almost nothing to make: most small things made of numbers never go through the memory.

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

## And also: windows, games and blocks

- **`ui`** makes windows with buttons, fields, lists and sliders in a few lines, like [the calculator](examples/calculator.coli).
- **`game`** has pictures, animations, music, gamepads and full screen, and `game.triangles` for 3D. [Play Nectar](https://sh4rk0000.github.io/colibri/play/nectar.html), or read [a smaller game](examples/flappy.coli). On a Mac and in a web page, the graphics card draws your games: an Apple M4 moves 5,000 pictures at 60 images per second. On Windows and Linux, all the cores of the processor draw them.
- **`coli build --web`** makes one web page of a program with a window or in the terminal. It works in any recent browser, on phones too: put it on GitHub Pages or itch.io, or just send the file. [Some to try](https://sh4rk0000.github.io/colibri/games.html).

<p align="center">
<a href="examples/nectar/nectar.coli"><img src="assets/nectar.png" height="300" alt="A hummingbird made of triangles flies over a river, between flowers, trees and mountains"></a>
<a href="examples/calculator.coli"><img src="assets/calculator.png" height="300" alt="A calculator with dark buttons"></a>
<br>
<sub>Both are plain Colibri: a 3D game with <a href="examples/nectar/engine.coli">its own 3D engine</a>, and a calculator in 60 lines. No picture is loaded: the programs draw everything.</sub>
</p>

**Never programmed?** [Blockibri](https://sh4rk0000.github.io/colibri/blocks/) is a small studio: blocks on one side, your game running on the other, and the real Colibri program under it. It works in your browser, with nothing to install. On your computer, `coli blocks` opens it for the programs of a folder.

<p align="center"><a href="https://sh4rk0000.github.io/colibri/blocks/"><img src="assets/blockibri.png" width="860" alt="Blockibri: colored blocks in the middle, a game that runs at the top right, and its program in Colibri below"></a></p>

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

## What is done, and what is next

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
- [x] Functions as values, and `match`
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

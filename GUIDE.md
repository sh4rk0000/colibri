# The Colibri guide

Colibri is first for servers and APIs, network tools and programs that work on data. It makes windows and games too. The whole language fits on this page: learn it in order, up to [Several files](#several-files), then go to what you came for. For a server, that is [Your own web site or API](#your-own-web-site-or-api).

A program is a text file that ends with `.coli`. To run it: `coli run file.coli`.

*[En français](GUIDE.fr.md)*

## Get Colibri

On Mac and Linux, in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
```

Then open a new terminal. `coli new` makes a folder with a small program to start from:

```sh
coli new hello
cd hello
coli run hello.coli
```

Everything is in the folder `.colibri` of your own folder, and the installer adds `coli` to your `PATH`. `coli update` gets the newest version, `coli uninstall` removes it all. On Windows, these two show the line to copy in PowerShell.

## Start with blocks: Blockibri

Never programmed? Move blocks, and they become a real Colibri program that you see growing next to them: [open Blockibri](https://sh4rk0000.github.io/colibri/blocks/). Nothing to install: games run there too, in a recent browser. On your computer, it opens and saves your files, and makes programs for your friends:

```sh
coli blocks              # the programs of this folder, in your browser
coli blocks game.coli    # this one
```

- The page is in English. The menu at the top also has French, and remembers it.
- Drag a block from the left, or tap it. A line goes under another one, a value with round ends goes inside a block, and one with pointed ends means yes or no.
- Click on a number, a text or a name to change it. In a text, `{name}` becomes the value of `name`.
- When something is wrong, the message is next to its block.
- The blocks and the text are the same program: change the one that you prefer, the other follows. Every Colibri program can be opened, and nothing is lost, comments included: only the spaces of the text are tidied.
- With Shift, a block takes those below with it. Drop it on the left to throw it away. Everything can be undone.
- Everything can be done with the keyboard: arrows to move, Enter to change, `/` to find a block. The menu `…` shows the others, and has light colors too.
- The lines between the panels can be moved, and your browser remembers where. "Step" runs your program slowly, one block at a time, and shows its variables.

On the web, your projects stay in your browser, and "Copy a link" gives a copy of one to somebody. With `coli blocks`, they are files, and Save (Ctrl S) writes them. Only your computer can open this page, and it stops by itself when you close it.

## Show and ask

```python coli
print("Hello")
print(1 + 2, "and", 3)          # several values, with a space between them
write("no new line")            # like print, but stays on the same line
print()
name = ask("Your name? ")       # the answer is always a text
print("Hello {name}, 2 + 2 = {2 + 2}")
age = number(ask("Your age? ")) # text -> number
```

`{ }` in a text shows a value. For a real brace: `\{`. What follows `#` is a comment.

## Values

```python coli
a = 5                # number
b = 2.5              # decimal number
ok = true            # true or false
word = "hi"          # text, with " or '
long = """
several
lines
"""
a, b = b, a          # swap
a += 1               # also -= *= /= //= %= **=
```

A variable always keeps the same kind of value: a number stays a number, a text stays a text.

| | |
|---|---|
| `+ - *` | as usual |
| `/` | division (`7 / 2` gives `3.5`) |
| `//` and `%` | whole division and remainder (`7 // 2` gives `3`, `7 % 2` gives `1`) |
| `**` | power |
| `== != < <= > >=` | compare (`0 < x < 10` works too) |
| `and or not` | |
| `in` | is inside: `"a" in word`, `5 in 1 to 10` |

## Choose and repeat

```python coli
x = 7
if x > 10
    print("big")
else if x > 5
    print("medium")
else
    print("small")

repeat 3
    print("hey")

for i in 1 to 5                # 1 2 3 4 5: the end is included
    print(i)

for i in 10 to 0 step -5       # 10 5 0
    print(i)

while x > 0
    x -= 1
    if x == 5
        continue               # go to the next turn
    if x == 2
        break                  # leave the loop
```

`repeat` alone repeats forever, until a `break`. What is "inside" is moved 4 spaces to the right.

In one line: `word = "big" if x > 10 else "small"`.

## Lists

The first place is **0**. `-1` is the last one.

```python coli
l = [3, 1, 2]
l.add(9)
print(l[0], l[-1], len(l))
l[0] = 10
print(l[1 to 2])               # a part, end included
l.sort()
for x in l
    print(x)
for i, x in l                  # the place and the value
    print(i, x)
zeros = [0] * 100
doubles = [x * 2 for x in l]           # a new list from another one
small = [x for x in l if x < 5]        # keep only some
```

| | |
|---|---|
| `add(x)` `insert(place, x)` | add at the end, or at a place |
| `remove(x)` `remove_at(place)` `pop()` `clear()` | remove a value, a place, the last one, everything |
| `sort()` `sort_by("life")` `reverse()` `shuffle()` | sort, sort things, turn around, mix |
| `find(x)` | the place of x, or -1 |
| `join(", ")` | glue into one text |
| `copy()` | a separate copy |

`b = a` doesn't copy a list: both names show the same one. Use `a.copy()`.

## Maps

```python coli
ages = {"bob": 12, "zoe": 30}
ages["max"] = 7
print(ages["bob"], ages.get("nobody", 0))   # get has a value for when it's missing
if "zoe" in ages
    print("found")
for name, age in ages
    print(name, age)
ages.remove("bob")
print(ages.keys(), ages.values(), len(ages))
```

Keys are texts or whole numbers.

## Texts

```python coli
t = "Hello World"
print(t.upper(), t.lower(), len(t), t[0], t[0 to 4])
print(t.replace("World", "you"), t.split(" "), t.find("World"))
print(t.starts_with("He"), t.ends_with("d"), "  a ".trim(), "ab" * 3)
for letter in t
    write(letter, "")
print("score: " + 5)
```

`split()` with nothing cuts into words, `lines()` cuts into lines. Accents and emojis count as one letter.

## Functions

```python coli
func greet(name, word = "Hello")     # word has a default value
    print("{word} {name}")

func double(x)
    return x * 2

greet("Bob")
greet("Bob", word = "Bye")
print(double(4), double("ab"))       # works with everything that can be multiplied

score = 0
func win()
    global score                     # to change a variable of the main program
    score += 10
win()
print(score)
```

A function can always *read* the variables of the main program. To *change* them, it needs `global`.

## Things

A `thing` groups values and functions. Each value has a start.

```python coli
thing Player
    name = "?"
    life = 100
    items = []

    func hit(damage)
        life -= damage
        if life < 0
            life = 0

    func alive()
        return life > 0

a = Player("Bob")
b = Player(name = "Zoe", life = 50)
b.hit(60)
b.items.add("sword")
print(b.alive(), b)

players = [a, b]
players.sort_by("life")
print(players[0].name)
```

Inside the thing, use `life` directly. `self` is the whole thing, for example to put it in a list.

## When something goes wrong

```python coli
try
    age = number(ask("Your age? "))
    print("In 10 years: {age + 10}")
catch error
    print("Sorry: {error}")

func pay(money, price)
    if price > money
        fail("not enough money")
    return money - price
```

When a line of the `try` fails, the program jumps to the `catch`. To do nothing there, write `pass`: it is a line that does nothing, useful wherever something will come later. `fail(...)` makes your own error. Without a `try`, an error stops the program with a clear message.

The words of the errors of Colibri can change from one version to the next, and somebody can ask for them in another language: show them, but don't compare them. `if error == "can't divide by zero"` could work for you and not for a friend. Check before instead, with `is_number(...)`, `file_exists(...)` or `if b != 0`. The text that you give to `fail` never changes: you can compare that one.

## Many choices: `match`

```python coli
key = "a"
x = 100
match key
    "left", "a"                  # one of these
        x -= 5
    "right", "d"
        x += 5
    else                         # all the others; it can be left out
        print("?")

for age in [2, 9, 40]
    match age
        0 to 3: print("baby")    # the end is included, and short lines can stay together
        4 to 17: print("child")
        else: print("adult")
```

The first value that fits wins, and only its lines are done. There is nothing to stop at the end: a `break` leaves the loop around, like in an `if`. For other tests, like `x > 10`, use `if`.

## Functions as values

The name of a function without ( ) is the function itself. It can be given to another function, or kept in a variable, a list, a map or a thing. With ( ), it is called.

```python coli
func double(x)
    return x * 2

func each(list, f)
    return [f(x) for x in list]
print(each([1, 2, 3], double), each(["one", "three"], len))

func jump()
    print("up!")
func crouch()
    print("down!")
actions = {"up": jump, "down": crouch}
actions["up"]()

func size(word)
    return -len(word)
words = ["fig", "banana", "kiwi"]
words.sort_by(size)              # sorts with what the function gives for each one
print(words)
```

`player.hit` works too, and remembers which player. When several functions can come at the same place and you use their result, they must all give the same kind of value.

## Several files

`use "tools"` at the left edge brings everything from `tools.coli`, in the same folder: its functions, its things and its variables. A file used several times is only added once.

In a bigger program, `import tools` is better: the names stay in their own box, so two files can both have a `start`.

```python
import tools
import "parts/enemies" as bad       # a file in a folder, with a shorter name

tools.start()
boss = bad.Boss(life = 500)
print(tools.version)
```

The variables of an imported file can be read from outside, but only its own functions can change them.

## Packages

A package is something ready-made to import. Get one, then import it:

```sh
coli add table
```

```python
import table
table.show([["Zoe", "12"], ["Max", "7"]], "name, points")
```

| | |
|---|---|
| `coli find game` | look for a package: the official ones, then those of everybody |
| `coli add table` | an [official package](packages): `table` `chart` `csv` `stats` `dates` `pattern` `terminal` `luck` `markdown` `tiles` |
| `coli add user/project` | the project of anybody on GitHub |
| `coli add user/project@v1.2` | a chosen version |
| `coli add` | get again everything written in `packages.txt` |
| `coli remove table` | remove it |

Packages go in the folder `packages`, and `packages.txt` remembers the exact versions. Give `packages.txt` with your program: `coli add` gets the same packages on another computer. To get the newest version of one, add it again.

The page [Packages](https://sh4rk0000.github.io/colibri/packages/) shows them all, with their functions and their source.

A package is a program like yours: it can read and delete files. Nobody checks those that are not official, so read them first. `coli add` says who made it, and how many lines there are to read.

**Make yours:** put `hello.coli` in a GitHub project named `hello` (or `coli-hello`). That's all: `coli add you/hello`. If it needs other packages, leave its `packages.txt` next to it.

**So that others find it:** on the page of your project on GitHub, click on the wheel next to *About* and add the topic `colibri-package`. A little later, it is in `coli find` and on the page Packages.

## Use every core of the computer

Put `parallel` in front of a one-line list, and all the cores share the work. The results come back in the right order.

```python coli
func work(n)
    total = 0
    for i in 1 to n
        total += i % 7
    return total

results = parallel [work(n * 1000) for n in 1 to 100]
print(sum(results))
```

Sharing the work costs only a few millionths of a second, so a game can do it in every picture. It is worth it when all the turns together take longer than that, or wait for the Internet: `pages = parallel [web.get(a) for a in addresses]`.

Inside, a function can read everything, but only change what it made itself. Give the result with `return`. Colibri checks it, so the cores can never disturb each other. Only the real program checks this: `coli step`, the steps of Blockibri and the page to try Colibri do the turns one after the other, and let it pass.

## The Internet: `web`

```python
import web

page = web.get("https://example.com")
answer = web.post("https://example.com/form", "name=Zoe")
web.download("https://example.com/cat.png", "cat.png")
secret = web.get("https://example.com/me", {"Authorization": "Bearer 1234"})
print(web.encode("two words"))          # safe inside an address: two%20words
```

A page that doesn't answer is an error, that `try` can catch. `web` uses the program `curl`, that Windows, Mac and most Linux systems have.

## Your own web site or API

This is what Colibri is made for first. A site waits for somebody, looks at what they want, and answers:

```python
import web

site = web.serve(8000)
print("Open {site.address}")
repeat
    page = site.next()                  # waits for somebody
    if page.path == "/"
        name = page.get("name", "you")  # from /?name=Zoe, or from a form
        page.answer("<h1>Hello {web.escape(name)}</h1>")
    elif page.path == "/score"
        page.json({"score": 12})
```

Always put what people write in `web.escape`: without it, somebody could put a program in your page. A page that you don't answer says "404, this page doesn't exist".

| | |
|---|---|
| `page.path` `page.method` | `"/score"`, and `"GET"` or `"POST"` (a form with `method="post"`) |
| `page.get(name, start)` `page.all(name)` | a value of the address or of a form, all of them when a name comes several times |
| `page.answer(html)` `page.text(t)` `page.json(x)` | the answer. A number after it is its status: `page.answer("Sorry", 500)` |
| `page.redirect("/")` `page.not_found()` | go to another page, this page doesn't exist |
| `page.cookie(name)` `page.set_cookie(name, value, days)` | a text that the browser of the visitor keeps |
| `page.header(name)` `page.set_header(name, value)` | the lines around the page |
| `page.body` `page.host` | what was sent, the address of the visitor |
| `page.file(name)` `page.files(name)` | a file of a form, all of them: see below |
| `site.files("public")` | gives the files of a folder by itself: `public/cat.png` is at `/cat.png` |
| `site.next(0.5)` | wait for half a second at most: then the path is `""` |

`web.serve(8000)` is only for your own computer. To let the others come: `web.serve(8000, everybody = true)`, and they open `http://` followed by the address of your computer and `:8000`. A slow visitor never blocks the others. One request can be 10 MB at most (`max_mb = 200` for more), and hidden files and links in the folder are never given.

An error stops the whole site, so put a `try` around what depends on the visitor:

```python
repeat
    page = site.next()
    try
        age = number(page.get("age"))
        page.answer("In 10 years: {age + 10}")
    catch error
        print(error)
```

### A real API

It keeps notes in a file, answers in JSON, and says what is wrong with a broken request. It is in [`examples/api.coli`](examples/api.coli):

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

The status says how it went: 201 for something new, 404 when there is nothing there, 400 when the request is wrong. [The README](README.md#put-it-on-a-server) shows how to put it on a Linux server: one file to copy.

What is not there yet: a SQL database, websockets, HTTP/2, and what accounts need (nothing hashes a password, and `random` is not made for secrets). A site also works on one request after the other: a page that computes for a long time makes the others wait.

For pages, see [`examples/site.coli`](examples/site.coli), a guest book.

### Files sent by visitors

```python
make_folder("photos")
site = web.serve(8000, max_mb = 50)     # nobody can send more than 50 MB at once
repeat
    page = site.next()
    if page.path == "/"
        page.answer("""
<form method="post" action="/photo" enctype="multipart/form-data">
<input type="file" name="photo"> <button>Send</button>
</form>""")
    elif page.path == "/photo" and page.method == "POST"
        photo = page.file("photo")
        if photo.size > 0
            print(photo.save("photos/{photo.safe_name}"))
        page.redirect("/")
```

The form needs its `enctype`. The other values are read with `page.get`, like always.

| | |
|---|---|
| `page.file(name)` | the file with this name in the form; its `size` is 0 when there is none |
| `page.files(name)` | a list, for `<input type="file" multiple>` |
| `f.save(path)` | keeps it, and gives its path: a second `cat.png` becomes `cat-2.png`. With `replace = true`, it takes the place of the old one |
| `f.size` `f.read()` | how many bytes, what is inside (for a file with text) |
| `f.safe_name` | its name, without anything dangerous: always this one in a path |
| `f.name` `f.type` | what the visitor says, `"../../cat.png"` and `"image/png"`: it can be a lie |

Save a file before you answer: after that, it is gone. Until then it is on the disk and not in the memory, so big files are fine. `safe_name` gives `evil.html.txt` for `evil.html`: a page that a stranger sends must not become a page of your site.

See [`examples/photos.coli`](examples/photos.coli) for a photo album.

### `https`

With `http`, anybody on the way (a café, a network) can read and change what goes through. With `https`, nobody can.

```python
site = web.serve_https()                # https://localhost:8443, to try it on your computer
```

The rest is the same. A browser believes a site when somebody that it knows signed its *certificate*. Here nobody did: the program makes one for `localhost`, and keeps it in `localhost.crt` and `localhost.key`. So the browser shows a warning. That is normal for your own tests: open the details and go on. Never do that on a site that isn't yours, and never ask it from your visitors.

**A real site** needs a name, like `example.com`, that leads to your computer or your server. The simplest way is to put the free program [Caddy](https://caddyserver.com) in front. It gets a certificate, renews it, and sends `http` to `https`. Your program doesn't change: it stays on `web.serve(8000)`, that only this computer can see.

```sh
caddy reverse-proxy --from example.com --to localhost:8000 --change-host-header
```

Then `page.host` is always this computer, and the address of the visitor is in `page.header("X-Forwarded-For")`.

**Without another program in front**, give the certificate and its key yourself:

```python
site = web.serve_https(443, certificate = "site.crt", key = "site.key", everybody = true, redirect = 80)
```

`redirect = 80` also opens the port for `http`, and sends everybody from there to `https`. The two files are read again when they change, without a stop. With [certbot](https://certbot.eff.org), that gets free certificates:

1. Start the site for the first time with `web.serve_https(443, everybody = true, redirect = 80)`.
2. In another terminal: `certbot certonly --webroot -w FOLDER -d example.com`, where `FOLDER` is the one where your program runs. The site shows by itself the proof that certbot leaves there.
3. Start it again with `certificate = "/etc/letsencrypt/live/example.com/fullchain.pem"` and `key = "/etc/letsencrypt/live/example.com/privkey.pem"`. certbot renews them, the site follows.

On Linux, the ports 80 and 443 and these files are only for the administrator (`sudo`): one more reason to prefer Caddy.

Colibri is young: before a site handles money, health or the data of many people, have it looked at by a security expert, or put it behind a known server such as Caddy.

`https` uses [Mbed TLS](https://github.com/Mbed-TLS/mbedtls), with TLS 1.2 and 1.3. It is only in the programs that use `serve_https` (about 250 KB). If you give such a program to others, give [`LICENSES.txt`](LICENSES.txt) with it.

## Keep things between two runs: `store`

```python
import store

scores = store.open("scores.db")
best = scores.get("zoe", 0)             # 0 when nothing was saved yet
scores.set("zoe", best + 10)
print(scores.get("zoe", 0))
```

Everything can be saved: numbers, texts, lists, maps, things. What you `get` is of the same kind as the start that you give.

```python
thing Player
    name = "?"
    life = 100
    items = []

p = scores.get("player", Player())
p.items.add("sword")
scores.set("player", p)                 # p is a copy: set it again to save its changes

scores.add("log", "a new sword")        # one more item in a list
for line in scores.list("log", "")      # "" shows what is in the list
    print(line)
```

| | |
|---|---|
| `set(name, value)` `get(name, start)` | save, read |
| `add(name, item)` `list(name, example)` | a list that grows: quick, even when it is long |
| `has(name)` `remove(name)` | is it there, forget it |
| `names()` `names("player")` | all the names, those that begin with `player` |
| `close()` | the end of the program does it too |

Each `set` goes to the file at once: a program that stops or crashes loses nothing. If the power is cut, only the last instants can be missing, and the file still works. Only one program at a time can use a file. If you add a value to a `thing`, what was saved before gets its normal start.

If the disk damaged the file, `open` says it. `store.repair("scores.db")` then saves all that can still be read, and keeps the damaged file next to it.

## JSON: `json`

```python coli
import json

data = json.read("\{\"name\": \"Zoe\", \"friends\": [\{\"name\": \"Max\", \"age\": 12\}]\}")
print(data.text("name"), data.number("friends.0.age"))
for friend in data.items("friends")
    print(friend.text("name"))
if data.has("email")
    print(data.text("email"))

thing Save
    level = 3
    items = ["sword"]
print(json.write(Save()))               # any value, also lists, maps and things
```

| | |
|---|---|
| `json.read(text)` `json.load(file)` | from a text, from a file |
| `text(place)` `number(place)` `bool(place)` | a value, at a place like `"friends.0.name"` |
| `items(place)` `keys(place)` | all that is in a list, the names in an object |
| `has(place)` `get(place)` | is it there, this part only |
| `json.write(x)` `json.save(file, x)` | to a text, to a file |

## Other computers: `net`

A message is a line of text. The server waits for the next news, from anybody:

```python
import net

server = net.server(4000)
repeat
    client = server.next()
    if client.news == "joined"
        client.send("Welcome!")
    elif client.news == "message"
        server.send_all("somebody says {client.text}")
    elif client.news == "left"
        print("bye")
```

```python
import net

c = net.connect("192.168.1.20", 4000)
c.send("hello")
print(c.read())
c.close()
```

| | |
|---|---|
| `c.send(text)` `c.read()` | one message. A text of several lines arrives as several messages: to keep it whole, send it as JSON |
| `c.write(text)` `c.read_some()` | exactly these letters, for other protocols |
| `c.read(0.5)` `server.next(0.5)` | wait for half a second at most: then the text, or the `news`, is `""` |
| `c.open` `c.host` `c.name` | still there? its address, and a name that you choose |
| `server.clients` `server.send_all(text)` | everybody |
| `net.server(4000, "127.0.0.1")` | for this computer only |

All the computers of your network can join `net.server(4000)`: good to play together at home, but anybody there can send it anything. While you try things alone, or for a program that is only for you, use `net.server(4000, "127.0.0.1")`.

UDP is faster, but a packet can get lost. Good for the positions in a game:

```python
u = net.udp(5000)                       # without a number, the system chooses one
u.send("192.168.1.20", 5000, "x=12")
p = u.read()
print(p.text, p.host, p.port)
```

## Windows and games: `game`

```python coli
import game

game.open("My game", 800, 600)
x = 400
while game.running()                    # 60 times per second, until the window is closed
    if game.key("left")
        x -= 5
    if game.key("right")
        x += 5
    game.clear("black")
    game.circle(x, 300, 20, "red")
    game.text("Use the arrows", 20, 20)
```

| | |
|---|---|
| `clear(color)` | paint everything |
| `rect(x, y, width, height, color, round = 8)` `circle(x, y, radius, color)` | shapes |
| `line(x1, y1, x2, y2, color, thick)` | a line |
| `text(t, x, y, color, size)` `text_width(t, size)` | letters |
| `image("cat.png", x, y, scale)` `image_width(file)` `image_height(file)` | a PNG or JPEG picture |
| `key("left")` `pressed("space")` | is it down, did it go down just now |
| `typed()` | the letters typed since the last image, with any keyboard |
| `mouse_x()` `mouse_y()` `mouse_down()` `clicked()` `wheel()` | the mouse; also `clicked("right")` |
| `pad("a")` `pad_pressed("a")` `stick("x")` `has_pad()` | a gamepad |
| `sound("jump.wav")` `beep(440, 0.1)` | sounds, many at once if needed |
| `music("song.wav", volume = 0.5)` `stop_music()` | a sound that starts again at the end |
| `full_screen()` `full_screen(false)` | the drawing grows with the screen |
| `open(title, 800, 600, resize = true)` `width()` `height()` | a window that the user can resize |
| `touch(x1, y1, w1, h1, x2, y2, w2, h2)` | do two rectangles touch? |
| `picture(colors, width, height)` | a list of colors that you computed, row by row (red \* 65536 + green \* 256 + blue), stretched to the window |
| `make_picture("hero", colors, width, height)` | the same list becomes a picture, that `image("hero", x, y)` shows |
| `triangles(corners, picture)` | many triangles at once, for 3D: see below |
| `pixel(x, y)` `close()` | the color of a point, close the window |

(0, 0) is the top left corner. A color is a name, or `"#ff8800"`, or `"#ff880080"` to see through. See [`examples/flappy.coli`](examples/flappy.coli) for a whole game.

**Pictures** can be turned (in degrees), flipped, or cut in parts. For an animation, put the drawings side by side in one file, say how many there are, and choose one with `part`. After the last one comes the first one again:

```python
game.image("cat.png", x, y, scale = 2, turn = 45)
game.image("walk.png", x, y, columns = 6, part = time() * 10, flip = true)   # 10 drawings per second
game.image("hero.png", x, y, scale = 4, smooth = false)                      # big sharp squares, for pixel art
```

A file with several lines of drawings also has `rows`: `columns = 6, rows = 4, part = 13`.

**3D.** Everything in 3D is made of triangles. Your program computes where their corners are in the window, and `game.triangles` fills them all at once. What is close hides what is behind, in any order. Each corner has 9 numbers: `x`, `y`, its distance, red, green, blue (0 to 255), its opacity (0 to 1), and its place in the picture if there is one (from 0 to 1, else write 0):

```python coli
import game

func corner(angle, y, color)                # a point that turns around the middle
    far = 4 + sin(angle)
    return [200 + cos(angle) * 400 / far, 150 + y * 400 / far, far] + color + [1.0, 0, 0]

game.open("A pyramid", 400, 300)
top = [200.0, 60, 4, 255, 255, 255, 1, 0, 0]
while game.running()
    game.clear("black")
    corners = []
    for side in 0 to 3
        angle = time() + side * pi / 2
        corners += corner(angle, 0.5, [255.0, 60, 60]) + corner(angle + pi / 2, 0.5, [60.0, 60, 255]) + top
    game.triangles(corners)
```

With a distance of 0, a triangle is like the other drawings: it goes over what is already there. `light = true` adds its colors to what is behind, for a flame or a lamp. See [`examples/nectar`](examples/nectar) for a whole 3D game.

**The graphics card.** On a Mac and in a web page, the graphics card draws your game, so thousands of pictures can move at once. There is nothing to change in the program. Everywhere else, and when there is no usable card, the processor draws the same thing. Reading many points with `pixel` in each image gives this work back to the processor. `game.has_card()` says if the card is drawing: a big game can show less when it is false. If something looks wrong on a computer, `COLIBRI_CARD=0` in front of the command turns the card off.

**Gamepads** have the buttons `a b x y l r l2 r2 l3 r3 select start` and `left right up down` (the cross, or the left stick). `stick("x")` and `stick("y")` go from -1 to 1, and `x2` and `y2` are for the right stick. For a second player: `game.pad("a", 2)`. They can be plugged in while the game runs.

## Buttons and fields: `ui`

```python coli
import ui

ui.open("Hello", 320, 330)
name = ""
size = 20
loud = false
while ui.running()                      # until the window is closed
    ui.label("Your name")
    name = ui.field(name)
    size = ui.slider(size, 10, 40)
    loud = ui.check("Louder", loud)
    if ui.button("Say hello", main = true)
        print("Hello {name}" + "!" * (3 if loud else 1))
    ui.label("Hello {name}", size = size)
```

Everything is drawn again each time that something happens, one thing under the other. There are no places to compute, and nothing to connect: a button says if it was clicked, a field gives back its text.

| | |
|---|---|
| `title(t)` `label(t, size, color, align)` | a text, on several lines if it is long |
| `button(t)` `button(t, main = true)` | true when it was clicked; `main` is in color, and Enter in a field also clicks on it |
| `field(text, "hint")` `field(text, secret = true)` | a text to change |
| `check(t, on)` | a box to check |
| `slider(value, low, high, step)` | a number to move |
| `list(items, chosen)` `menu(items, chosen)` | choose an item, in a list or in a menu that opens |
| `image("cat.jpg", height)` `line()` `space(20)` | a picture, a line, some room |
| `columns(4)` `columns("2 1")` `columns(1)` | what follows goes side by side, with these widths; back to normal |
| `sides("1 2")` `next_side()` | two stacks side by side: go to the next one, and after the last one, under them |
| `look("dark")` | dark or `"light"` |

Tab, Enter, Space and the arrows work everywhere, and a page that is too long scrolls. The window rests while nothing happens. For a clock or something that moves, `ui.running(0.02)` comes back at least every 0.02 seconds. See [`examples/calculator.coli`](examples/calculator.coli).

## Every ready-to-use function

| | |
|---|---|
| `print` `write` `ask` | show, ask |
| `number(t)` `text(x)` `is_number(t)` | convert, check |
| `round(x)` `round(x, 2)` `floor` `ceil` `abs` | |
| `min` `max` `sum` | on a list (`min` and `max` also on several numbers) |
| `sqrt` `sin` `cos` `tan` `asin` `acos` `atan` `atan2` `exp` `log` `log10` `pi` | maths |
| `random(1, 6)` `random()` `pick(list)` | whole number, number from 0 to 1, random item |
| `len(x)` | size of a text, a list, a map |
| `wait(0.5)` `time()` `date()` | wait, seconds, date and time |
| `read_file(f)` `write_file(f, t)` `append_file(f, t)` `file_exists(f)` `delete_file(f)` | files |
| `list_files(d)` `make_folder(d)` `folder_exists(d)` | folders |
| `color(t, "red")` `clear()` | color a text (red, green, yellow, blue, pink, cyan, white, gray, bold), clear the terminal |
| `fail("why")` | stop with an error |
| `args()` `quit()` | words given at the start, stop |

## Change it while it runs

`coli watch app.coli` runs a program, and starts it again each time that you save it. The files that it imports count too, and the pictures, the sounds and the pages that it names.

- While there is a mistake, it is shown once, and the last version that worked goes on.
- A window opens again at the same place, and the keyboard stays in your editor. The program starts from its beginning.
- With `web.serve`, the pages that are open load themselves again.
- Ctrl+C stops everything.

## See each line: step by step

`coli step app.coli` stops before each line, and shows the values of the variables. A star means that a value has just changed.

```
    1  func twice(n)                                in twice, called on line 7
>   2      r = n * 2                                * n = 1
    3      return r                                 the main program
    4                                                 total = 0
    5  total = 0                                      i = 1
    6  for i in 1 to 3
    7      total += twice(i)
```

| | |
|:--|:--|
| Enter, or ↓ | the next line |
| `i`, or → | into the function that this line calls |
| `o` | out of this function |
| `b`, or ← | back: yes, you can go back |
| `12` then Enter | go to line 12 |
| `g` | go on to the end, or to the mistake. Another key stops it on the way |
| `q` | quit |

In Blockibri, the button with the stairs does the same: the block that runs lights up, from the speed of a snail to the one of a hare. In VS Code, choose "Step by step" in the menu next to the ▷ button, and click in the margin where you want to stop.

Step by step, a program can't do everything: the files that it writes stay in memory, `wait` doesn't wait, the window of a game is not shown, and `web.serve`, `net` and `store` don't work.

## See what is slow

`coli speed app.coli` runs a program as fast as always, then says where the time goes:

```
game.coli ran for 344 ms, with 341 ms of work.

  line 6    81%  █████████   if x in seen
  line 23   13%  ██          words.add("word {i}")
  line 15    4%  █           total += i * i % 7

Memory: 199 MB made. It was cleaned 2 times, and that took 2% of the time.
  line 23   99%   197 MB  words.add("word {i}")

To make it faster:
  line 6   `seen` is a list, so `in` looks at its items one after the other. A map finds at once: seen[x] = true to put x in it, then `x in seen`
```

The time that a program spends waiting, for an answer or for `wait`, is not work. With `parallel`, the work of all the cores is added. For a game, you also get the time of each image, and the slowest ones: close the window to see the result. Ctrl+C works too.

## Tidy your program

`coli tidy app.coli` puts the spaces in order: 4 for each level, one around `=` and `+`, one after a comma, an empty line between long functions. `coli tidy .` does all the programs of a folder.

Only spaces and empty lines change, never what the program does. Comments and numbers that you lined up stay lined up. With a mistake in the program, nothing is written. `coli tidy --check .` only says which files are not tidy.

## Share your program

`coli build app.coli` makes `app-windows.exe`, `app-linux`, `app-linux-arm`, `app-mac` and `app-mac-intel`. Each one works alone, with nothing to install.

### Put it on the web

`coli build --web game.coli` makes one page, `game.html`. A double click opens it. To give it to everybody, put it on any site: GitHub Pages, or itch.io (kind of project: HTML). It works in the browsers made since 2022, on phones too, almost as fast as on a computer.

- **Files.** The pictures, sounds and texts that your program names, like `"bird.png"`, go in the page. For a folder, the name must end with a `/`, like in `"levels/{n}.txt"`. The command says what it put in. `--with levels` adds a file or a folder. Links that lead to another place stay out: what is behind can be private.
- **What the program saves**, with `write_file` or `store`, stays in the browser of each player.
- **On a phone**, a finger is the mouse. A game that looks at the arrows, at space or at a few letters gets buttons for them.
- A program without a window shows its text in the page, and `ask` works.
- `web.get` only reads the sites that allow it. `net` and `web.serve` can't work in a page: `coli build` tells you.
- A `parallel` uses one core, and a function can call itself about 5000 times deep. Browsers only play sounds after the first click or key.

## Good to know

- Names like `web` and `game` come with Colibri: `import game` works even next to your own `game.coli`. For yours, write `import "./game"`.
- Whole numbers go up to about 9 billion billion. Past that, the program stops with an error instead of giving a wrong result.
- Decimal numbers show 15 digits at most.
- A function that nobody calls is not fully checked. `coli check` tells you which ones.
- Colibri speaks English on every computer. For French, or a little Spanish, put `COLIBRI_LANG=fr` or `COLIBRI_LANG=es` in front of the command: `COLIBRI_LANG=fr coli run app.coli`. In PowerShell: `$env:COLIBRI_LANG = "fr"`. The programs that you make listen to it too, and a page made with `COLIBRI_LANG=fr coli build --web game.coli` stays in French. The web pages have a menu for it, and VS Code the setting `colibri.language`. To add your language, translate a copy of [`languages/fr.txt`](languages/fr.txt).
- A few errors can't be caught, like a computer with no memory left.

# The Colibri guide

The whole language fits on this page. A program is a text file that ends with `.coli`. To run it: `coli run file.coli`.

*[En français](GUIDE.fr.md)*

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

When a line of the `try` fails, the program jumps to the `catch`. `fail(...)` makes your own error. Without a `try`, an error stops the program with a clear message.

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
| `coli add table` | an [official package](packages): `table`, `chart`, `csv`, `stats` |
| `coli add user/project` | the project of anybody on GitHub |
| `coli add user/project@v1.2` | a chosen version |
| `coli add` | get again everything written in `packages.txt` |
| `coli remove table` | remove it |

Packages go in the folder `packages`, and `packages.txt` remembers the exact versions. Give `packages.txt` with your program: `coli add` gets the same packages on another computer. To get the newest version of one, add it again.

A package is a program like yours: it can read and delete files. Only add those you trust.

**Make yours:** put `hello.coli` in a GitHub project named `hello` (or `coli-hello`). That's all: `coli add you/hello`. If it needs other packages, leave its `packages.txt` next to it.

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

## Share your program

`coli build game.coli` makes `game-windows.exe`, `game-linux`, `game-linux-arm`, `game-mac` and `game-mac-intel`. Each one works alone, with nothing to install.

## Good to know

- Whole numbers go up to about 9 billion billion. Past that, the program stops with an error instead of giving a wrong result.
- Decimal numbers show 15 digits at most.
- A function that nobody calls is not fully checked. `coli check` tells you which ones.
- A few errors can't be caught, like a computer with no memory left.

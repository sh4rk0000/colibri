# Official packages

`coli add table`, then `import table` in your program.

| Package | What it does |
|:--|:--|
| [`table`](table/table.coli) | `table.show(rows, "name, points")` draws a table in the terminal |
| [`chart`](chart/chart.coli) | `chart.bars({"Zoe": 12, "Max": 7})` draws bars, `chart.line([1, 5, 2])` a tiny curve |
| [`csv`](csv/csv.coli) | `csv.load("notes.csv")` and `csv.save("notes.csv", rows)`, for Excel and others |
| [`stats`](stats/stats.coli) | `stats.mean(l)` `median` `spread` `common` `count` |
| [`dates`](dates/dates.coli) | `dates.add("2026-12-27", 30)` `between` `day_name` `show` `calendar`, in English or in French |
| [`pattern`](pattern/pattern.coli) | `pattern.find_all(t, "#")` finds the numbers, `pattern.replace("12 cats", "# cats", "$1 dogs")`, `pattern.matches(file, "*.png")` |
| [`terminal`](terminal/terminal.coli) | `terminal.menu("What now?", ["Play", "Leave"])` `yes` `frame` `rainbow` `slowly` `progress` |
| [`luck`](luck/luck.coli) | `luck.dice("2d6+1")` `deck` `deal` `chance` `pick_from` `name`, for games |
| [`markdown`](markdown/markdown.coli) | `markdown.page(read_file("notes.md"))` makes a page for `web.serve` |
| [`tiles`](tiles/tiles.coli) | maps drawn with letters, walls, coins and jumps for `game` |

Each one is a single file, easy to read and to copy. To make yours and let others find it, see the [guide](../GUIDE.md#packages). All the packages, also those of others: [the page Packages](https://sh4rk0000.github.io/colibri/packages/).

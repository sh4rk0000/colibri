# Official packages

`coli add table`, then `import table` in your program.

| Package | What it does |
|:--|:--|
| [`table`](table/table.coli) | `table.show(rows, "name, points")` draws a table in the terminal |
| [`chart`](chart/chart.coli) | `chart.bars({"Zoe": 12, "Max": 7})` draws bars, `chart.line([1, 5, 2])` a tiny curve |
| [`csv`](csv/csv.coli) | `csv.load("notes.csv")` and `csv.save("notes.csv", rows)`, for Excel and others |
| [`stats`](stats/stats.coli) | `stats.mean(l)` `median` `spread` `common` `count` |

Each one is a single file, easy to read and to copy. To make yours, see the [guide](../GUIDE.md#packages).

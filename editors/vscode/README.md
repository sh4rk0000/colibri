# Colibri for VS Code

Everything to write [Colibri](https://github.com/sh4rk0000/colibri) programs (`.coli` files): a Run button, mistakes underlined while you type, suggestions, tips and colors.

## Start

1. [Install Colibri](https://github.com/sh4rk0000/colibri#start).
2. Download [colibri-vscode.vsix](https://github.com/sh4rk0000/colibri/releases/latest/download/colibri-vscode.vsix). In VS Code: Extensions, the `…` menu, **Install from VSIX**.
3. Make a file `hello.coli` and write in it: `print("Hello")`
4. Press **F5**, or the ▷ button at the top right.

## What it does

| | |
|:--|:--|
| **Run** (F5) | Saves the program and runs it in the terminal. If it was already running, it starts again. Two different programs can run together, like a server and its client. |
| **Step by step** | In the menu next to the ▷ button: the program stops at each line, or at the red points that you put in the margin, and shows its variables. The usual buttons work, also to go back. The window of a game is not shown there. |
| **Build for Windows, Linux and Mac** | In the menu next to the ▷ button. The programs appear next to your file. |
| **Mistakes** | Underlined while you type, even before you save, with a hint. Colibri shows one mistake at a time, the first one. If it is in an imported file, it is shown there and on the `import`. |
| **Functions that are not checked** | Three small dots under the name of a function that nothing calls yet: Colibri can't fully check it. |
| **Suggestions** | The ready-to-use functions with an example, what `web`, `json`, `net`, `store`, `game` and `ui` contain, what can follow a dot, and the names of your files. |
| **Tips** | Leave the mouse on a function to see what it does. |
| **Snippets** | Type `func`, `thing`, `if`, `ifelse`, `match`, `for`, `foreach`, `while`, `repeat`, `try`, `game`, `server` or `client`, then Enter. |
| **Format Document** | Puts the spaces in order, with `coli tidy`. |

`else`, `elif` and `catch` go back under their `if`, `match` or `try` by themselves.

## Settings

`colibri.path`: where the program `coli` is. You only need it when Colibri is in an unusual place. When it is empty, `coli` is looked for in your `PATH`, then in `.colibri` in your own folder, where the installer puts it.

`colibri.language`: Colibri speaks English. Choose `fr` for French, or `es` for a little Spanish. The names of the commands and of the settings stay in English.

`colibri.runAgainWhenSaved`: the program that you run starts again each time that you save one of its files. While there is a mistake, the last version that worked goes on.

## Safety

- In a folder that you don't trust ([restricted mode](https://code.visualstudio.com/docs/editor/workspace-trust)), nothing is started and no other file is read. Colors, snippets and suggestions still work.
- A folder can't choose the program `coli`: `colibri.path` only works in your own settings.
- Running a program always needs a click or a key. Looking for mistakes never runs it.

## Install it from the sources

You need Python, and nothing else:

```sh
python3 editors/vscode/pack.py
```

This makes `colibri-0.4.0.vsix`, to install in the same way.

To work on the extension: it is plain JavaScript without any dependency. `cargo test --test editor` tests it, and tells when a new function of the language is missing in `words.json`.

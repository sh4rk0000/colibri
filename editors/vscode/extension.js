// What VS Code calls. The work itself is in coli.js, outline.js and suggest.js.
"use strict";

const fs = require("fs");
const os = require("os");
const path = require("path");
const vscode = require("vscode");
const coli = require("./coli");
const { NAME, outline, lineUp, usedFile, importedFiles } = require("./outline");
const { suggest, explain } = require("./suggest");

const INSTALL = "https://github.com/sh4rk0000/colibri#start";
const PAUSE = 400; // milliseconds without typing before looking for mistakes
const LONGEST = 1 << 20; // a file bigger than this is not read for the suggestions

let found = null; // the program coli
let told = false; // the message "Colibri was not found" comes once
let tooOld = false;
let mistakes; // what is underlined
const answers = new Map(); // address of a document -> [{ uri, diagnostic }]
const waiting = new Map(); // address of a document -> its timer, or the check that is running

/** In English, or in the language of the setting. pack.py puts the translations in languages.json. */
let words = {};
const t = (text, ...values) => (words[text] || text).replace(/\{(\d)\}/g, (_, n) => values[n]);
function speak() {
  const name = vscode.workspace.getConfiguration("colibri").get("language");
  coli.speak(name);
  try {
    words = require("./languages.json")[name] || {};
  } catch {
    words = {}; // started from the sources
  }
}

const isColibri = (doc) => doc.languageId === "colibri" && ["file", "untitled"].includes(doc.uri.scheme);
const key = (uri) => uri.toString();

// ------------------------------------------------------------------ the program coli

function findColi(asked) {
  const chosen = vscode.workspace.getConfiguration("colibri").get("path");
  if (!found || !coli.isFile(found)) {
    found = coli.find(chosen);
  }
  if (!found && (asked || !told)) {
    told = true;
    const button = t("Install Colibri");
    const why = chosen
      ? t("There is no coli at {0}: look at the setting colibri.path. It is needed to run programs and to show mistakes.", chosen)
      : t("Colibri is not on this computer yet, or I can't find it. It is needed to run programs and to show mistakes.");
    vscode.window
      .showInformationMessage(why, button)
      .then((b) => b === button && vscode.env.openExternal(vscode.Uri.parse(INSTALL)));
  }
  return found;
}

/** Nothing is started, and no other file is read, for a folder that the user doesn't trust. */
function trusted(asked) {
  if (!vscode.workspace.isTrusted && asked) {
    const button = t("Show");
    vscode.window
      .showInformationMessage(t("This folder is in restricted mode. To run its programs, tell VS Code that you trust it."), button)
      .then((b) => b === button && vscode.commands.executeCommand("workbench.trust.manage"));
  }
  return vscode.workspace.isTrusted;
}

// ------------------------------------------------------------------ files

/** The place of a document on the disk. For a new one, where it could be. */
function fileOf(doc) {
  if (doc.uri.scheme === "file") return doc.uri.fsPath;
  const folder = vscode.workspace.workspaceFolders?.find((f) => f.uri.scheme === "file");
  return path.join(folder ? folder.uri.fsPath : os.homedir(), `${path.basename(doc.uri.path)}.coli`);
}
const openFile = (file) => vscode.workspace.textDocuments.find((d) => d.uri.scheme === "file" && d.uri.fsPath === file);

/** The text of a file as it is on the screen, else on the disk, else null. */
function read(file) {
  const doc = openFile(file);
  if (doc) return doc.getText();
  if (!vscode.workspace.isTrusted) return null;
  try {
    const about = fs.statSync(file);
    return about.isFile() && about.size < LONGEST ? fs.readFileSync(file, "utf8") : null;
  } catch {
    return null;
  }
}

/** All the files that this one brings, with itself. */
function filesOf(file, seen = new Set()) {
  const text = seen.has(file) ? null : read(file);
  if (text === null) return seen;
  seen.add(file);
  const o = outline(text);
  for (const u of o.uses) filesOf(usedFile(file, u.name), seen);
  for (const i of o.imports) {
    const other = importedFiles(file, i.name).find((f) => read(f) !== null);
    if (other) filesOf(other, seen);
  }
  return seen;
}

/** A file brought by `use` can need the names of the program around it: finds that program. */
function programOf(file, seen = new Set([file])) {
  let names = [];
  try {
    names = fs.readdirSync(path.dirname(file)).filter((n) => n.endsWith(".coli")).slice(0, 300);
  } catch {
    return file;
  }
  for (const name of names) {
    const other = path.join(path.dirname(file), name);
    if (seen.has(other)) continue;
    const text = read(other);
    if (!text || !/^use\s/m.test(text)) continue;
    if (outline(text).uses.some((u) => usedFile(other, u.name) === file)) {
      return programOf(other, seen.add(other));
    }
  }
  return file;
}

// ------------------------------------------------------------------ mistakes

function forget(uri) {
  const before = waiting.get(key(uri));
  if (before) before.stop();
  waiting.delete(key(uri));
}

function checkSoon(doc, pause = PAUSE) {
  if (!isColibri(doc)) return;
  forget(doc.uri);
  const timer = setTimeout(() => check(doc), pause);
  waiting.set(key(doc.uri), { stop: () => clearTimeout(timer) });
}

async function check(doc) {
  if (doc.isClosed || !trusted()) return;
  const program = findColi();
  if (!program) return;
  const file = fileOf(doc);
  const task = coli.check(program, programOf(file), file, doc.getText());
  waiting.set(key(doc.uri), task);
  const answer = await task.done;
  if (waiting.get(key(doc.uri)) !== task) return; // the text changed since
  waiting.delete(key(doc.uri));
  if (answer.old && !tooOld) {
    tooOld = true;
    const button = t("Update Colibri");
    vscode.window
      .showInformationMessage(t("This version of Colibri is too old to show mistakes while you type."), button)
      .then((b) => b === button && vscode.env.openExternal(vscode.Uri.parse(INSTALL)));
  }
  answers.set(key(doc.uri), [...answer.mistakes.flatMap((m) => underline(doc, file, m)), ...answer.unchecked.flatMap((n) => notChecked(doc, n))]);
  show();
}

function underline(doc, file, mistake) {
  const message = mistake.text || [mistake.message, mistake.hint && `Hint: ${mistake.hint}`].filter(Boolean).join("\n"); // coli 0.3 has no `text`
  if (mistake.file === file) return [{ uri: doc.uri, diagnostic: diagnostic(rangeOf(doc.getText(), mistake), message) }];
  // in another file: there, and on the line that brings it
  const out = [];
  const there = mistake.file
    ? t("There is a mistake in {0}, line {1}: {2}", path.basename(mistake.file), mistake.line, message)
    : t("There is a mistake in a module of Colibri: {0}", message);
  const line = bringing(doc, file, mistake.file);
  const other = line === undefined ? null : diagnostic(doc.lineAt(line).range, there);
  if (mistake.file) {
    const uri = vscode.Uri.file(mistake.file);
    const range = rangeOf(read(mistake.file) || "", mistake);
    out.push({ uri, diagnostic: diagnostic(range, message), from: key(doc.uri) });
    if (other) other.relatedInformation = [new vscode.DiagnosticRelatedInformation(new vscode.Location(uri, range), mistake.message)];
  }
  if (other) out.push({ uri: doc.uri, diagnostic: other });
  return out;
}

function diagnostic(range, message, severity = vscode.DiagnosticSeverity.Error) {
  const d = new vscode.Diagnostic(range, message, severity);
  d.source = "Colibri";
  return d;
}

/** The word at a line and column of Colibri: they start at 1, and an emoji counts for one letter. */
function rangeOf(text, { line, column }) {
  const lines = text.split(/\r\n|\n/);
  const n = Math.min(Math.max(line - 1, 0), lines.length - 1);
  const full = lines[n].trimEnd();
  let start = Array.from(full).slice(0, Math.max(column - 1, 0)).join("").length;
  if (start >= full.length) start = Math.max(full.length - 1, 0); // at the end of the line: its last letter
  const word = new RegExp(`${NAME}|[\\d][\\d_.]*|"(?:[^"\\\\]|\\\\.)*"|'(?:[^'\\\\]|\\\\.)*'|["'].*|.`, "uy");
  word.lastIndex = start;
  const m = word.exec(full);
  return new vscode.Range(n, start, n, start + (m ? m[0].length : 0));
}

/** The line of the `import` or `use` of this document that leads to a file. */
function bringing(doc, from, wanted) {
  const { uses, imports } = outline(doc.getText());
  if (!wanted) return imports[0]?.line;
  const leads = (files) => files.some((f) => filesOf(f).has(wanted));
  const found = uses.find((u) => leads([usedFile(from, u.name)])) || imports.find((i) => leads(importedFiles(from, i.name)));
  return found?.line;
}

/** A function that nobody calls is not fully checked: a small sign under its name. */
function notChecked(doc, name) {
  const o = outline(doc.getText());
  const [first, second] = name.split(".");
  const list = second ? (o.things.find((t) => t.name === first) || { functions: [] }).functions : o.functions;
  const f = list.find((x) => x.name === (second || first));
  if (!f) return [];
  const start = doc.lineAt(f.line).text.indexOf(f.use);
  const range = new vscode.Range(f.line, start, f.line, start + f.name.length);
  const message = t("Nothing uses `{0}` yet, so it is not fully checked.", f.name);
  return [{ uri: doc.uri, diagnostic: diagnostic(range, message, vscode.DiagnosticSeverity.Hint) }];
}

function show() {
  const all = new Map();
  for (const { uri, diagnostic, from } of [...answers.values()].flat()) {
    if (from && openFile(uri.fsPath)?.isDirty) continue; // seen on the disk, but the text on the screen is newer
    const list = all.get(key(uri)) || [uri, []];
    all.set(key(uri), list);
    const same = (d) => d.message === diagnostic.message && d.range.isEqual(diagnostic.range);
    if (!list[1].some(same)) list[1].push(diagnostic);
  }
  mistakes.forEach((uri) => all.has(key(uri)) || all.set(key(uri), [uri, []])); // corrected
  mistakes.set([...all.values()]);
}

function checkAll() {
  vscode.workspace.textDocuments.forEach((d) => checkSoon(d));
}

// ------------------------------------------------------------------ run and build

async function start(action, name, uri) {
  if (!trusted(true)) return;
  let doc = uri ? await vscode.workspace.openTextDocument(uri) : vscode.window.activeTextEditor?.document;
  if (!doc || !isColibri(doc)) {
    vscode.window.showInformationMessage(t("Open a .coli file first."));
    return;
  }
  const program = findColi(true);
  if (!program) return;
  if (doc.isUntitled) {
    const saved = await vscode.workspace.save(doc.uri); // asks for a name
    if (!saved) return;
    uri = saved;
  } else {
    uri = doc.uri;
  }
  const file = uri.fsPath;
  for (const f of filesOf(file)) {
    const d = openFile(f);
    if (d?.isDirty && !(await d.save())) {
      vscode.window.showWarningMessage(t("{0} can't be saved, so nothing was started.", path.basename(f)));
      return;
    }
  }
  if (action === "step") {
    // from the first line, or directly to the points in the margin
    const marked = vscode.debug.breakpoints.some((b) => b.enabled && b.location && key(b.location.uri) === key(uri));
    const config = { type: "colibri", request: "launch", name: `${name} ${path.basename(file)}`, program: file, stopOnEntry: !marked };
    await vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder(uri), config);
    return;
  }
  await stop(action, file);

  // a "process" task has no shell, keeps its terminal open at the end, and can read the keyboard
  const again = action === "run" && vscode.workspace.getConfiguration("colibri").get("runAgainWhenSaved");
  const how = new vscode.ProcessExecution(program, [again ? "watch" : action, file], { cwd: path.dirname(file), env: coli.language() });
  const scope = vscode.workspace.getWorkspaceFolder(uri) || vscode.TaskScope.Global;
  const task = new vscode.Task({ type: "colibri", action, file }, scope, `${name} ${path.basename(file)}`, "Colibri", how, []);
  task.presentationOptions = { reveal: vscode.TaskRevealKind.Always, panel: vscode.TaskPanelKind.Dedicated, focus: action === "run", clear: true, echo: false };
  await vscode.tasks.executeTask(task);
}

/** Stops this program if it still runs. Others go on: a server and its client can run together. */
async function stop(action, file) {
  const before = vscode.tasks.taskExecutions.find(({ task: { definition: d } }) => d.type === "colibri" && d.action === action && d.file === file);
  if (!before) return;
  await new Promise((resolve) => {
    const end = vscode.tasks.onDidEndTask((e) => e.execution === before && done());
    const timer = setTimeout(() => done(), 3000);
    const done = () => {
      clearTimeout(timer);
      end.dispose();
      resolve();
    };
    before.terminate();
  });
}

/** Two quick clicks: the second one waits for the first. */
let last = Promise.resolve();
function command(action, name) {
  return (uri) => {
    last = last.catch(() => {}).then(() => start(action, name, uri instanceof vscode.Uri ? uri : undefined));
    return last;
  };
}

// ------------------------------------------------------------------ step by step

const stepping = {
  /** `coli step --debugger` speaks the language of the debuggers of VS Code. */
  createDebugAdapterDescriptor() {
    const program = trusted(true) && findColi(true);
    return program ? new vscode.DebugAdapterExecutable(program, ["step", "--debugger"], { env: coli.language() }) : undefined;
  },
  /** Without a launch.json: the program on the screen. */
  resolveDebugConfiguration(folder, config) {
    if (config.type) return config;
    command("step", t("Step by step"))();
    return undefined;
  },
};

// ------------------------------------------------------------------ while typing

function help(item) {
  const text = new vscode.MarkdownString();
  text.appendCodeblock(item.kind === "thing" ? `thing ${item.use}` : item.use, "colibri");
  // comments of a file can come from anybody: no pictures or links from there
  if (item.what && item.ours) text.appendMarkdown(`${item.what}\n`);
  else if (item.what) text.appendText(`${item.what}\n`);
  if (item.example) text.appendCodeblock(item.example, "colibri");
  return text;
}

const suggestions = {
  provideCompletionItems(doc, position) {
    const Kind = vscode.CompletionItemKind;
    const kinds = { function: Kind.Function, variable: Kind.Variable, thing: Kind.Class, module: Kind.Module, word: Kind.Keyword };
    const line = doc.lineAt(position.line).text;
    const followed = /^[\p{L}\p{N}_]*\s*\(/u.test(line.slice(position.character));
    return suggest(doc.getText(), doc.offsetAt(position), fileOf(doc), read).map((s, i) => {
      const item = new vscode.CompletionItem(s.name, kinds[s.kind]);
      item.sortText = String(i).padStart(5, "0");
      item.detail = s.use === s.name ? undefined : s.use;
      item.documentation = help(s);
      if (["function", "thing"].includes(s.kind) && !followed) {
        item.insertText = new vscode.SnippetString(s.use.endsWith("()") ? `${s.name}()` : `${s.name}($0)`);
      }
      if (["else", "elif", "catch"].includes(s.name) && /^\s*\p{L}*$/u.test(line.slice(0, position.character))) {
        item.additionalTextEdits = moved(doc, position.line, s.name);
      }
      return item;
    });
  },
};

const tips = {
  provideHover(doc, position) {
    const tip = explain(doc.getText(), doc.offsetAt(position), fileOf(doc), read);
    return tip && new vscode.Hover(tip.items.map(help), new vscode.Range(doc.positionAt(tip.start), doc.positionAt(tip.end)));
  },
};

/** The change that puts an `else` under its `if`. */
function moved(doc, line, word) {
  const spaces = lineUp(doc.getText(), line, word);
  const now = /^\s*/.exec(doc.lineAt(line).text)[0];
  return spaces === null ? [] : [vscode.TextEdit.replace(new vscode.Range(line, 0, line, now.length), spaces)];
}

const lining = {
  provideOnTypeFormattingEdits(doc, position) {
    const m = /^\s*(else|elif|catch)$/.exec(doc.lineAt(position.line).text);
    return m ? moved(doc, position.line, m[1]) : [];
  },
};

const tidying = {
  async provideDocumentFormattingEdits(doc) {
    const program = trusted() && findColi();
    const text = doc.getText();
    const after = program ? await coli.tidy(program, text) : null;
    if (after === null || after === text) return [];
    return [vscode.TextEdit.replace(new vscode.Range(doc.positionAt(0), doc.positionAt(text.length)), after)];
  },
};

// ------------------------------------------------------------------ start and stop

function activate(context) {
  speak();
  mistakes = vscode.languages.createDiagnosticCollection("colibri");
  const files = [
    { language: "colibri", scheme: "file" },
    { language: "colibri", scheme: "untitled" },
  ];
  context.subscriptions.push(
    mistakes,
    vscode.commands.registerCommand("colibri.run", command("run", t("Run"))),
    vscode.commands.registerCommand("colibri.step", command("step", t("Step by step"))),
    vscode.debug.registerDebugAdapterDescriptorFactory("colibri", stepping),
    vscode.debug.registerDebugConfigurationProvider("colibri", stepping),
    vscode.commands.registerCommand("colibri.build", command("build", t("Build"))),
    vscode.languages.registerCompletionItemProvider(files, suggestions, "."),
    vscode.languages.registerHoverProvider(files, tips),
    vscode.languages.registerOnTypeFormattingEditProvider(files, lining, "e", "f", "h"),
    vscode.languages.registerDocumentFormattingEditProvider(files, tidying),
    vscode.workspace.onDidOpenTextDocument((d) => checkSoon(d, 0)),
    vscode.workspace.onDidChangeTextDocument((e) => e.contentChanges.length && checkSoon(e.document)),
    vscode.workspace.onDidSaveTextDocument((d) => isColibri(d) && checkAll()), // others may import it
    vscode.workspace.onDidCloseTextDocument((d) => {
      forget(d.uri);
      if (answers.delete(key(d.uri))) show();
    }),
    vscode.workspace.onDidGrantWorkspaceTrust(checkAll),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!e.affectsConfiguration("colibri")) return;
      speak();
      found = null;
      told = tooOld = false;
      checkAll();
    }),
    { dispose: () => [...waiting.values()].forEach((w) => w.stop()) },
  );
  checkAll();
}

module.exports = { activate };

// A small stand-in for the module `vscode`, with only what extension.js uses, for the tests.
"use strict";

const path = require("path");
const { pathToFileURL, fileURLToPath } = require("url");

class Position {
  constructor(line, character) {
    Object.assign(this, { line, character });
  }
}
class Range {
  constructor(a, b, c, d) {
    this.start = a instanceof Position ? a : new Position(a, b);
    this.end = a instanceof Position ? b : new Position(c, d);
  }
  isEqual(o) {
    return JSON.stringify(this) === JSON.stringify(o);
  }
}
class Uri {
  constructor(scheme, place) {
    Object.assign(this, { scheme, path: place });
  }
  static file(file) {
    return new Uri("file", pathToFileURL(file).pathname);
  }
  static parse(text) {
    return Object.assign(new Uri("https", ""), { text });
  }
  get fsPath() {
    return fileURLToPath(`file://${this.path}`);
  }
  toString() {
    return `${this.scheme}:${this.path}`;
  }
}
class Doc {
  constructor(file, text, isDirty = false) {
    const uri = typeof file === "string" ? Uri.file(file) : file;
    Object.assign(this, { uri, text, isDirty, languageId: "colibri", isUntitled: uri.scheme === "untitled", saved: 0 });
  }
  getText() {
    return this.text;
  }
  lineAt(line) {
    const text = this.text.split("\n")[line];
    return { text, range: new Range(line, 0, line, text.length) };
  }
  offsetAt(p) {
    return this.text.split("\n").slice(0, p.line).join("\n").length + (p.line ? 1 : 0) + p.character;
  }
  positionAt(n) {
    const before = this.text.slice(0, n).split("\n");
    return new Position(before.length - 1, before[before.length - 1].length);
  }
  async save() {
    this.isDirty = false;
    require("fs").writeFileSync(this.uri.fsPath, this.text);
    return true;
  }
}
class MarkdownString {
  constructor() {
    this.value = "";
  }
  appendCodeblock(t) {
    this.value += `[${t}]`;
  }
  appendMarkdown(t) {
    this.value += t;
  }
  appendText(t) {
    this.value += t.replace(/[\\`*_{}[\]()#+\-.!~]/g, "\\$&");
  }
}
const holds = (...names) =>
  class {
    constructor(...values) {
      names.forEach((n, i) => (this[n] = values[i]));
    }
  };

function event() {
  const all = new Set();
  const on = (f) => {
    all.add(f);
    return { dispose: () => all.delete(f) };
  };
  on.fire = (x) => [...all].forEach((f) => f(x));
  return on;
}

const vscode = {
  Position, Range, Uri, Doc, MarkdownString,
  Location: holds("uri", "range"),
  Diagnostic: holds("range", "message", "severity"),
  DiagnosticRelatedInformation: holds("location", "message"),
  DiagnosticSeverity: { Error: 0, Hint: 3 },
  CompletionItem: holds("label", "kind"),
  CompletionItemKind: { Function: 2, Variable: 5, Class: 6, Module: 8, Keyword: 13 },
  SnippetString: holds("value"),
  Hover: holds("contents", "range"),
  TextEdit: { replace: (range, text) => ({ range, text }) },
  ProcessExecution: holds("process", "args", "options"),
  Task: holds("definition", "scope", "name", "source", "execution", "problemMatchers"),
  TaskScope: { Global: 1 }, TaskRevealKind: { Always: 1 }, TaskPanelKind: { Dedicated: 2 },

  // what the tests look at, and change
  messages: [], underlined: new Map(), uris: new Map(), settings: {}, commandsMade: {}, providers: {}, started: [],

  env: { language: "en" },
  l10n: { t: (text, ...values) => text.replace(/\{(\d)\}/g, (_, n) => values[n]) },
  languages: {
    createDiagnosticCollection: () => ({
      forEach: (f) => vscode.uris.forEach((uri) => f(uri)),
      set: (all) =>
        all.forEach(([uri, list]) => {
          const name = path.basename(uri.path);
          if (list.length) vscode.underlined.set(name, list) && vscode.uris.set(name, uri);
          else vscode.underlined.delete(name) && vscode.uris.delete(name);
        }),
    }),
    registerCompletionItemProvider: (_, p) => (vscode.providers.complete = p),
    registerHoverProvider: (_, p) => (vscode.providers.hover = p),
    registerOnTypeFormattingEditProvider: (_, p) => (vscode.providers.type = p),
    registerDocumentFormattingEditProvider: (_, p) => (vscode.providers.format = p),
  },
  window: {
    showInformationMessage: async (m) => void vscode.messages.push(m),
    showWarningMessage: async (m) => void vscode.messages.push(m),
  },
  DebugAdapterExecutable: holds("command", "args", "options"),
  debug: {
    breakpoints: [],
    registerDebugAdapterDescriptorFactory: (_, f) => (vscode.providers.debugger = f),
    registerDebugConfigurationProvider: (_, p) => (vscode.providers.launch = p),
    startDebugging: async (_, config) => void vscode.started.push(config),
  },
  commands: { registerCommand: (name, f) => (vscode.commandsMade[name] = f) },
  workspace: {
    isTrusted: true, textDocuments: [], workspaceFolders: undefined,
    getConfiguration: () => ({ get: (name) => vscode.settings[name] }),
    getWorkspaceFolder: () => undefined,
    openTextDocument: async (uri) => vscode.workspace.textDocuments.find((d) => d.uri.toString() === uri.toString()),
    onDidOpenTextDocument: event(), onDidChangeTextDocument: event(), onDidSaveTextDocument: event(),
    onDidCloseTextDocument: event(), onDidGrantWorkspaceTrust: event(), onDidChangeConfiguration: event(),
  },
  tasks: {
    taskExecutions: [],
    onDidEndTask: event(),
    executeTask: async (task) => {
      const execution = { task };
      execution.terminate = () => {
        vscode.tasks.taskExecutions = vscode.tasks.taskExecutions.filter((e) => e !== execution);
        vscode.started.push(`stop ${task.definition.action} ${path.basename(task.definition.file)}`);
        setTimeout(() => vscode.tasks.onDidEndTask.fire({ execution }), 5);
      };
      vscode.tasks.taskExecutions.push(execution);
      vscode.started.push(task);
      return execution;
    },
  },
};
module.exports = vscode;

// Tests of the extension without VS Code: COLI=path/of/coli node test.js
// (`cargo test` starts it when there is a node, or the VS Code of this computer, which has one)
"use strict";

process.env.COLIBRI_LANG = "en";
const assert = require("assert");
const fs = require("fs");
const Module = require("module");
const os = require("os");
const path = require("path");

const fake = require("./vscode");
const load = Module._load;
Module._load = (name, ...rest) => (name === "vscode" ? fake : load(name, ...rest));
const { kinds, outline, lineUp } = require("../outline");
const { suggest, explain } = require("../suggest");
const coli = require("../coli");
const extension = require("../extension");

const ROOT = path.join(__dirname, "../../..");
const COLI = path.resolve(process.env.COLI || path.join(ROOT, "target/release", process.platform === "win32" ? "coli.exe" : "coli"));
const tests = {};

function programs(dir = ROOT) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    if (e.isDirectory()) return ["target", "node_modules", "toolchain"].includes(e.name) || e.name.startsWith(".") ? [] : programs(path.join(dir, e.name));
    return e.name.endsWith(".coli") ? [path.join(dir, e.name)] : [];
  });
}
/** `|` in the text is the cursor. */
function at(text, files = {}) {
  const offset = text.indexOf("|");
  const read = (f) => files[path.basename(f)] ?? null;
  return [text.replace("|", ""), offset, path.resolve("/p/main.coli"), read];
}
const names = (text, files) => suggest(...at(text, files)).map((x) => x.name);
const tip = (text, files) => (explain(...at(text, files)) || { items: [] }).items.map((x) => x.use);

tests["what is text, code and comment"] = () => {
  const same = (text, want) => assert.strictEqual(kinds(text).join(""), want, text);
  same('a="b"#c', "ccttt##");
  same('"a{b}c"', "tttittt");
  same('"{f("x")}"', "ttiittti" + "tt");
  same('"\\{a"', "ttttt");
  same('"""a"b\n"""c', "tttttttttt" + "c");
  same('"a\nb', "ttcc");
  same('"{a\nb', "ttic" + "c");
};

tests["what is in a file"] = () => {
  const o = outline(`import game
import "parts/enemies" as bad
use "tools"
# Says hello.
func greet(name, word = "a, b")   # not this
    for i, x in [1, 2]
        y = 5
thing Player
    life = 100     # points
    func hit(damage)
        life -= damage
été, b = 1, 2
text = "func no()"
l = [
    1]
if text == "x"
    z = 3
`);
  assert.deepStrictEqual(o.imports.map((i) => [i.name, i.alias]), [["game", "game"], ["parts/enemies", "bad"]]);
  assert.deepStrictEqual(o.uses.map((u) => u.name), ["tools"]);
  assert.deepStrictEqual(o.functions.map((f) => [f.use, f.what, f.line, f.end]), [['greet(name, word = "a, b")', "Says hello.", 4, 6]]);
  assert.deepStrictEqual(o.things.map((t) => [t.name, t.fields.map((f) => [f.name, f.value, f.what]), t.functions.map((f) => f.use)]), [["Player", [["life", "100", "points"]], ["hit(damage)"]]]);
  assert.deepStrictEqual(o.variables.filter((v) => !v.inside).map((v) => v.name), ["été", "b", "text", "l", "z"]);
  assert.deepStrictEqual(o.variables.filter((v) => v.inside).map((v) => v.name), ["name", "word", "i", "x", "y", "damage"]);
  for (const f of programs()) {
    const text = fs.readFileSync(f, "utf8");
    assert.strictEqual(outline(text).functions.length, (text.match(/^func /gm) || []).length, f);
  }
};

tests["suggestions"] = () => {
  const has = (text, wanted, not = [], files = {}) => {
    const got = names(text, files);
    for (const w of wanted) assert(got.includes(w), `${text}\nneeds ${w}, got ${got}`);
    for (const w of not) assert(!got.includes(w), `${text}\ndoesn't need ${w}, got ${got}`);
  };
  has("pr|", ["print", "if", "pi"]);
  has("l = [1]\nl.|", ["add", "sort_by"], ["upper", "keys"]);
  has("l = [1]\nl.a|", ["add"], ["upper"]);
  has('"abc".|', ["upper"], ["add"]);
  has("[1, 2].|", ["add"], ["upper"]);
  has('t = "a b".split(" ")\nt.|', ["add"], ["upper"]);
  has('t = ask("?")\nt.|', ["upper"], ["add"]);
  has("m = {}\nm.|", ["keys"], ["upper"]);
  has("x = f()\nx.|", ["add", "upper", "keys"]);
  has("n = 5\nn.|", [], ["add", "upper"]);
  assert.deepStrictEqual(names("3.|"), []);
  has("import game\ngame.|", ["circle", "running"], ["add", "print"]);
  has("import json as j\nd = j.read(t)\nd.|", ["items", "text"], ["add", "save"]);
  has('import json\nd = json.load("a")\nd.get("b").|', ["items"], ["add"]);
  has("import net\ns = net.server(1)\nc = s.next()\nc.|", ["news", "send"], ["clients"]);
  has("import net\ns = net.server(1)\nwhile true\n    c = s.next()\n    c.|", ["news", "send"], ["clients"]);
  has("import |", ["web", "json", "net", "game"], ["print"]);
  has("import tools\ntools.|", ["area", "Boss", "version"], ["inside", "print"], { "tools.coli": "version = 3\nfunc area(w)\n    inside = 1\nthing Boss\n    life = 1\n" });
  has("import tools\nb = tools.Boss()\nb.|", ["life"], ["area"], { "tools.coli": "thing Boss\n    life = 1\n" });
  has('use "tools"\n|', ["area", "version"], [], { "tools.coli": "version = 3\nfunc area(w)\n    x = 1\n" });
  const thing = "thing Player\n    life = 100\n    items = []\n    func hit(damage)\n        points = 1\n        ";
  has(`${thing}|\n`, ["life", "hit", "damage", "points", "Player"]);
  has(`${thing}self.|\n`, ["life", "hit"], ["damage", "add"]);
  has(`${thing}items.|\n`, ["add"], ["life"]);
  has(`${thing}a\np = Player()\n|`, ["p"], ["life", "damage", "points"]);
  has(`${thing}a\np = Player()\np.|`, ["life", "hit"], ["damage"]);
  has(`${thing}a\np = Player()\np.items.|`, ["add"], ["hit"]);
  has('name = 1\nprint("hello {na|}")', ["name"]);
  has('name = "a"\nprint("hello {name.|}")', ["upper"], ["add"]);
  assert.deepStrictEqual(names('print("hel|lo")'), []);
  assert.deepStrictEqual(names('x = "hel|'), []);
  assert.deepStrictEqual(names("# hel|\nx = 1"), []);
  assert.deepStrictEqual(names("func he|"), []);
  // files that bring each other
  has("import a\na.|", ["f"], [], { "a.coli": "import main\nfunc f()\n    main.g()\n", "main.coli": "import a\n" });
  has('use "a"\n|', ["f"], [], { "a.coli": 'use "a"\nuse "main"\nfunc f()\n    g()\n', "main.coli": 'use "a"\n' });
  for (const f of programs()) {
    const text = fs.readFileSync(f, "utf8");
    for (let i = 0; i < text.length; i += 97) suggest(text, i, f, () => null) && explain(text, i, f, () => null);
  }
};

tests["tips"] = () => {
  assert.deepStrictEqual(tip("pri|nt(1)"), ["print(values...)"]);
  assert.deepStrictEqual(tip('print("a pri|nt")'), []);
  assert.deepStrictEqual(tip("l = []\nl.ad|d(1)"), ["add(x)"]);
  assert.deepStrictEqual(tip("import game\ngame.k|ey(1)"), ["key(name)"]);
  assert.deepStrictEqual(tip("import game\nga|me.key(1)"), ["game"]);
  assert.deepStrictEqual(tip("func area(w, h)\n    return w * h\nar|ea(1, 2)"), ["area(w, h)"]);
  assert.deepStrictEqual(tip("x|"), []);
};

tests["else goes back under its if"] = () => {
  const same = (text, word, want) => assert.strictEqual(lineUp(text, text.split("\n").length - 1, word), want, text);
  same("if a\n    b()\n    else", "else", "");
  same("if a\n    if b\n        c()\n        else", "else", "    ");
  same("if a\n    if b\n        c()\n    else", "else", null);
  same("if a\n    if b\n        c()\nelse", "else", null);
  same("if a\n    b()\nelse if c\n    d()\n    elif", "elif", "");
  same("try\n    if b\n        c()\n        catch", "catch", "");
  same("if a\n    b()\nx = 1\nelse", "else", null);
  same("\tif a\n\t\tb()\n\t\telse", "else", "\t");
  same("match k\n    1\n        b()\n        else", "else", "    ");
  same("match k\n    1\n        b()\n    else", "else", null);
  same("match k\n    1\n        if a\n            b()\n            else", "else", "        ");
};

tests["a new line after if, func..."] = () => {
  const rules = JSON.parse(fs.readFileSync(path.join(__dirname, "../language.json"), "utf8")).onEnterRules;
  const fits = (r, line, above) => new RegExp(r.beforeText).test(line) && (!r.previousLineText || new RegExp(r.previousLineText).test(above));
  const after = (line, above = "x = 1") => (rules.find((r) => fits(r, line, above)) || { action: {} }).action.indent;
  for (const l of ["if x > 3", '  if x == "#"', 'if x == "a: b"', "else", "else if x", "func f(a = {}, b = 'x')", "repeat", "for k in {1: 2}", "if x:", "try   # hop", "thing A", "match key", "match (a + b) % 2:", "match -x", '    "left", "a"', "    1 to 9, -5:", "    true"]) {
    assert.strictEqual(after(l), "indent", l);
  }
  for (const l of ["if x: print(1)", "iffy = 3", "x = 3", "# if", "print(1)", "return [", "return f(1,", "match = 3", "match(x)", "match -= 1", "match.x = 1", '"a": x -= 5']) assert.strictEqual(after(l), undefined, l);
  assert.strictEqual(after('    "b"', '    "a",'), undefined); // in a list
  assert.strictEqual(after("    1", "l = ["), undefined);
  for (const l of ["return", "    return x + 1", "break", "continue", "    pass"]) assert.strictEqual(after(l), "outdent", l);
  const start = Date.now();
  after(`if ${'a"b"{c}'.repeat(5000)}"`);
  assert(Date.now() - start < 1000);
};

tests["finding coli"] = () => {
  const folder = path.dirname(COLI);
  assert.strictEqual(coli.find(COLI), COLI);
  assert.strictEqual(coli.find(folder), COLI);
  assert.strictEqual(coli.find("coli"), null); // never from the folder that is open
  assert.strictEqual(coli.find("", { PATH: [".", "", folder].join(path.delimiter) }), COLI);
};

// ------------------------------------------------------------------ the extension with the real coli

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, test) {
  for (let i = 0; i < 200; i++) {
    if (test()) return;
    await wait(50);
  }
  assert.fail(`${what}: ${JSON.stringify([...fake.underlined])}`);
}
const folder = fs.mkdtempSync(path.join(os.tmpdir(), "colibri-test-"));
const dir = path.join(folder, process.platform === "win32" ? "l'été à deux" : 'l\'été "à" $HOME deux');
fs.mkdirSync(dir);
const file = (name) => path.join(dir, name);
const errors = (name) => (fake.underlined.get(name) || []).filter((d) => d.severity === 0);
const place = (d) => [d.range.start.line, d.range.start.character, d.range.end.character];
function open(name, text, dirty = false) {
  if (!dirty) fs.writeFileSync(file(name), text);
  const doc = new fake.Doc(file(name), text, dirty);
  fake.workspace.textDocuments.push(doc);
  fake.workspace.onDidOpenTextDocument.fire(doc);
  return doc;
}
function type(doc, text) {
  Object.assign(doc, { text, isDirty: true });
  fake.workspace.onDidChangeTextDocument.fire({ document: doc, contentChanges: [text] });
}
function close() {
  for (const d of fake.workspace.textDocuments.splice(0)) fake.workspace.onDidCloseTextDocument.fire(d);
  assert.strictEqual(fake.underlined.size, 0);
}

tests["nothing starts in a folder that is not trusted"] = async () => {
  fake.settings.path = COLI;
  fake.workspace.isTrusted = false;
  extension.activate({ subscriptions: [] });
  const doc = open("main.coli", "x = = 3\n");
  await wait(300);
  assert.strictEqual(fake.underlined.size, 0);
  await fake.commandsMade["colibri.run"]();
  assert.deepStrictEqual(fake.started, []);
  assert.match(fake.messages.pop(), /trust/);
  assert.deepStrictEqual(await fake.providers.format.provideDocumentFormattingEdits(doc), []);
  fake.workspace.isTrusted = true;
  fake.workspace.onDidGrantWorkspaceTrust.fire();
  await until("checked after the trust", () => errors("main.coli").length === 1);
  close();
};

tests["mistakes while typing"] = async () => {
  const doc = open("main.coli", "x = 1\n");
  type(doc, 'x = 1\nprint("😀é", nope(3))\n');
  await until("underlined", () => errors("main.coli").length === 1);
  assert.deepStrictEqual(place(errors("main.coli")[0]), [1, 13, 17]); // the emoji counts for two in VS Code
  type(doc, "prin(3)\n");
  await until("another one", () => /`prin`/.test(errors("main.coli")[0]?.message));
  assert.match(errors("main.coli")[0].message, /Hint: did you mean `print`\?/);
  type(doc, "x = (3\n");
  await until("another one", () => /never closed/.test(errors("main.coli")[0]?.message));
  type(doc, "x = 3 +\n");
  await until("the end of a line", () => /expected a value/.test(errors("main.coli")[0]?.message));
  assert.deepStrictEqual(place(errors("main.coli")[0]), [0, 6, 7]);
  type(doc, "x = 3\nfunc alone(a)\n    return a\n");
  await until("not checked", () => fake.underlined.get("main.coli")?.[0]?.severity === 3);
  assert.deepStrictEqual(place(fake.underlined.get("main.coli")[0]), [1, 5, 10]);
  assert.strictEqual(fs.readFileSync(file("main.coli"), "utf8"), "x = 1\n");
  close();
};

tests["a new file that is not on the disk"] = async () => {
  const doc = new fake.Doc(new fake.Uri("untitled", "Untitled-1"), "x = = 1\n");
  fake.workspace.textDocuments.push(doc);
  fake.workspace.onDidOpenTextDocument.fire(doc);
  await until("underlined", () => errors("Untitled-1").length === 1);
  close();
};

tests["mistakes in imported files"] = async () => {
  fs.writeFileSync(file("tools.coli"), "func half(x)\n    return x / nope\n");
  const doc = open("main.coli", "x = 1\nimport tools\ntools.half(3)\n");
  await until("both files", () => errors("tools.coli").length === 1 && errors("main.coli").length === 1);
  assert.deepStrictEqual(place(errors("tools.coli")[0]), [1, 15, 19]);
  assert.strictEqual(errors("main.coli")[0].range.start.line, 1);
  assert.match(errors("main.coli")[0].message, /mistake in tools.coli, line 2/);
  const tools = open("tools.coli", "func half(x)\n    return x / 2\n");
  fake.workspace.onDidSaveTextDocument.fire(tools);
  await until("all is well", () => errors("tools.coli").length + errors("main.coli").length === 0);
  assert(doc);
  close();
};

tests["a file brought by use knows its program"] = async () => {
  fs.writeFileSync(file("main.coli"), 'use "part"\nscore = 0\nwin("a")\n');
  const part = open("part.coli", "func win(x)\n    global score\n    score += 1\n    print(x)\n");
  await wait(600);
  assert.deepStrictEqual(errors("part.coli"), []);
  type(part, "func win(x)\n    global score\n    score += x\n");
  await until("typed from its program", () => errors("part.coli").length === 1);
  assert.strictEqual(errors("part.coli")[0].range.start.line, 2);
  close();
};

tests["run and build"] = async () => {
  fs.writeFileSync(file("tools.coli"), "func f()\n    print(1)\n");
  const tools = open("tools.coli", "func f()\n    print(2)\n", true);
  const doc = open("main.coli", "import tools\ntools.f()\n", true);
  const run = fake.commandsMade["colibri.run"];
  await Promise.all([run(doc.uri), run(doc.uri)]);
  const [first, stop, second] = fake.started;
  assert.strictEqual(stop, "stop run main.coli");
  assert.deepStrictEqual([second.execution.process, second.execution.args, second.execution.options.cwd], [COLI, ["run", file("main.coli")], dir]);
  assert.strictEqual(first.definition.file, file("main.coli"));
  assert(!tools.isDirty && !doc.isDirty);
  await run(tools.uri); // another program: the first one goes on
  assert.strictEqual(fake.tasks.taskExecutions.length, 2);
  await fake.commandsMade["colibri.build"](doc.uri);
  assert.deepStrictEqual(fake.started.pop().execution.args, ["build", file("main.coli")]);
  fake.settings.runAgainWhenSaved = true;
  await run(doc.uri);
  assert.deepStrictEqual(fake.started.pop().execution.args, ["watch", file("main.coli")]);
  delete fake.settings.runAgainWhenSaved;
  close();
};

tests["step by step"] = async () => {
  const doc = open("main.coli", "x = 1\nprint(x)\n", true);
  await fake.commandsMade["colibri.step"](doc.uri);
  const first = fake.started.pop();
  assert.deepStrictEqual([first.type, first.program, first.stopOnEntry], ["colibri", file("main.coli"), true]);
  assert(!doc.isDirty);
  fake.debug.breakpoints = [{ enabled: true, location: { uri: doc.uri } }];
  await fake.commandsMade["colibri.step"](doc.uri);
  assert.strictEqual(fake.started.pop().stopOnEntry, false);
  fake.debug.breakpoints = [];
  const adapter = fake.providers.debugger.createDebugAdapterDescriptor();
  assert.deepStrictEqual([adapter.command, adapter.args], [COLI, ["step", "--debugger"]]);
  close();
};

tests["words, tips and else in the editor"] = async () => {
  const doc = open("main.coli", "if true\n    print(1)\n    else\nle", true);
  const words = fake.providers.complete.provideCompletionItems(doc, new fake.Position(3, 2));
  assert.strictEqual(words.find((w) => w.label === "len").insertText.value, "len($0)");
  assert.strictEqual(words.find((w) => w.label === "clear").insertText.value, "clear()");
  const [change] = fake.providers.type.provideOnTypeFormattingEdits(doc, new fake.Position(2, 8));
  assert.deepStrictEqual([change.text, change.range.start.character, change.range.end.character], ["", 0, 4]);
  assert.match(fake.providers.hover.provideHover(doc, new fake.Position(1, 6)).contents[0].value, /Shows values/);
  assert.strictEqual(fake.providers.hover.provideHover(doc, new fake.Position(3, 1)), null);
  // the comment of a file is not trusted
  const other = open("other.coli", "# ![x](https://example.com/x.png)\nfunc f()\n    print(1)\nf()\n", true);
  assert(!fake.providers.hover.provideHover(other, new fake.Position(3, 0)).contents[0].value.includes("![x]("));
  close();
};

tests["Format Document"] = async () => {
  const format = async (text) => {
    const doc = open("main.coli", text, true);
    const changes = (await fake.providers.format.provideDocumentFormattingEdits(doc)).map((e) => e.text);
    close();
    return changes;
  };
  assert.deepStrictEqual(await format("import nowhere\nif 1<2\n  print( 1,2 )#é"), ["import nowhere\nif 1 < 2\n    print(1, 2) #é\n"]);
  assert.deepStrictEqual(await format("x=1\r\ny=2\r\n"), ["x = 1\r\ny = 2\r\n"]);
  assert.deepStrictEqual(await format("x = 1\n"), []);
  assert.deepStrictEqual(await format("x=(1\n"), []); // a mistake: nothing changes
};

tests["in English, or in the language of the setting"] = async () => {
  const file = path.join(os.tmpdir(), "colibri-language.coli");
  const said = async () => (await coli.check(COLI, file, file, "prin(1)").done).mistakes[0].text;
  delete process.env.COLIBRI_LANG;
  process.env.LC_ALL = process.env.LANG = "fr_FR.UTF-8"; // a computer in French
  assert.match(await said(), /doesn't exist\nHint: /);
  for (const name of [undefined, ""]) {
    coli.speak(name);
    assert.deepStrictEqual(coli.language(), {}); // COLIBRI_LANG of the person, or English
  }
  fake.settings.language = "fr";
  fake.workspace.onDidChangeConfiguration.fire({ affectsConfiguration: () => true });
  assert.match(await said(), /n'existe pas\nConseil : /);
  fake.settings.language = "en";
  process.env.COLIBRI_LANG = "fr";
  fake.workspace.onDidChangeConfiguration.fire({ affectsConfiguration: () => true });
  assert.match(await said(), /doesn't exist/);
  delete fake.settings.language;
  fake.workspace.onDidChangeConfiguration.fire({ affectsConfiguration: () => true });
  process.env.COLIBRI_LANG = "en";
};

tests["one message when coli is not there"] = async () => {
  fake.messages.length = 0;
  fake.settings.path = path.join(folder, "nowhere");
  fake.workspace.onDidChangeConfiguration.fire({ affectsConfiguration: () => true });
  const doc = open("main.coli", "x = 1\n");
  for (let i = 0; i < 3; i++) {
    type(doc, `x = ${i}\n`);
    await wait(500);
  }
  assert.strictEqual(fake.messages.length, 1);
  await fake.commandsMade["colibri.run"](doc.uri); // asked for: it answers each time
  assert.strictEqual(fake.messages.length, 2);
  close();
};

tests["one message when coli is too old"] = async () => {
  if (process.platform === "win32") return;
  fake.messages.length = 0;
  fs.writeFileSync(path.join(folder, "coli"), "#!/bin/sh\necho Error >&2\nexit 1\n", { mode: 0o755 });
  fake.settings.path = folder;
  fake.workspace.onDidChangeConfiguration.fire({ affectsConfiguration: () => true });
  const doc = open("main.coli", "x = = 1\n");
  await until("told", () => fake.messages.length === 1);
  type(doc, "x = = 2\n");
  await wait(700);
  assert.match(fake.messages.join(), /too old/);
  assert.strictEqual(fake.messages.length, 1);
  const format = () => fake.providers.format.provideDocumentFormattingEdits(doc);
  assert.deepStrictEqual(await format(), []);
  assert.strictEqual(fake.messages.length, 1);
  fs.writeFileSync(path.join(folder, "coli"), '#!/bin/sh\n[ "$1" = tidy ] && grep -q "= = 2" "$2" && echo "tidy = 1" > "$2"\n');
  assert.deepStrictEqual((await format()).map((e) => e.text), ["tidy = 1\n"]);
  close();
};

// ------------------------------------------------------------------ colors, with the engine of VS Code

function textmate() {
  const apps = ["/Applications/Visual Studio Code.app/Contents/Resources/app", "/usr/share/code/resources/app"];
  for (const app of apps) {
    try {
      const inside = path.join(app, "node_modules.asar");
      const wasm = fs.readFileSync(path.join(app, "node_modules.asar.unpacked/vscode-oniguruma/release/onig.wasm"));
      return [require(path.join(inside, "vscode-textmate")), require(path.join(inside, "vscode-oniguruma")), wasm];
    } catch {
      // not here
    }
  }
  return null;
}

tests["colors"] = async () => {
  const found = textmate();
  if (!found) return console.log("  (skipped: VS Code is not here)");
  const [tm, onig, wasm] = found;
  await onig.loadWASM(wasm);
  const rules = path.join(__dirname, "../syntaxes/colibri.json");
  const registry = new tm.Registry({
    onigLib: Promise.resolve({ createOnigScanner: (s) => new onig.OnigScanner(s), createOnigString: (s) => new onig.OnigString(s) }),
    loadGrammar: async () => tm.parseRawGrammar(fs.readFileSync(rules, "utf8"), rules),
  });
  const grammar = await registry.loadGrammar("source.colibri");
  /** The last scope of each letter. */
  const paint = (text) => {
    const out = [];
    let stack = tm.INITIAL;
    for (const line of text.split("\n")) {
      const r = grammar.tokenizeLine(line, stack);
      stack = r.ruleStack;
      for (const t of r.tokens) for (let i = t.startIndex; i < Math.min(t.endIndex, line.length); i++) out.push(t.scopes);
      out.push([]);
    }
    return out;
  };
  const is = (text, word, scope, n = 0) => {
    let i = -1;
    for (let k = 0; k <= n; k++) i = text.indexOf(word, i + 1);
    const scopes = paint(text)[i];
    const last = scopes[scopes.length - 1].replace(".colibri", "");
    assert(scope ? last.startsWith(scope) : ["source", "meta.embedded"].includes(last), `${word} in ${text}: ${scopes}`);
  };
  is("import tools", "import", "keyword.control.import");
  is('import "a/b" as c', "as", "keyword.control.import");
  is('use "a"', "use", "keyword.control.import");
  is("use = 3", "use", "");
  is("r = parallel [f(x) for x in l]", "parallel", "keyword");
  is("parallel = 3", "parallel", "");
  is("match key", "match", "keyword");
  is('    match "a"', "match", "keyword");
  is("match (a + b) * 2", "match", "keyword");
  is("match = 3", "match", "");
  is("match(x)", "match", "entity.name.function");
  is("print(match)", "match", "");
  is("    pass   # later", "pass", "keyword");
  is("pass = 3", "pass", "");
  is('"a {b + "c"} d"', "b", "");
  is('"a {b + "c"} d"', "c", "string");
  is('"a {b + "c"} d"', " d", "string");
  is('"{ {"a": 1}["a"] } d"', "d", "string");
  is('"""a\n"b" {len(x)}\n"""\nif x', "b", "string");
  is('"""a\n"b" {len(x)}\n"""\nif x', "len", "support.function");
  is('"""a\n"b" {len(x)}\n"""\nif x', "if", "keyword");
  is('"a {b\nif x', "if", "keyword"); // a mistake doesn't spread
  is('"a\nif x', "if", "keyword");
  is('"a\\{b}"', "b", "string");
  is('"\\n"', "\\n", "constant.character.escape");
  is('"\\q"', "\\q", "invalid");
  is('"#a"', "#", "string");
  is("func été(à)", "été", "entity.name.function");
  is("éifé = 3", "if", "");
  is("ifé = 3", "if", "");
  is("for i in 1 to 10 step 2", "to", "keyword");
  is("for i in 1 to 10 step 2", "step", "keyword");
  is("step = 3", "step", "");
  is("    x = 1 + step - to", "step", "");
  is("return to - 1", "to", "");
  is("a if step else b", "step", "");
  is("x = 1_000.5e-3", "e", "constant.numeric");
  is("game.clear(1)", "clear", "entity.name.function");
  is("clear()", "clear", "support.function");
  let letters = 0;
  for (const f of programs()) {
    const text = fs.readFileSync(f, "utf8").replace(/\r/g, "");
    const what = kinds(text);
    paint(text).forEach((scopes, i) => {
      if (text[i] === "\n" || !text[i] || scopes.some((s) => /punctuation.section.embedded/.test(s))) return;
      const kind = scopes.map((s) => (/^string/.test(s) ? "t" : /^comment/.test(s) ? "#" : /^meta.embedded/.test(s) ? "i" : "")).join("").slice(-1) || "c";
      assert.strictEqual(kind, what[i], `${f}: ${text.slice(i - 30, i + 30)}`);
      assert(!scopes.some((s) => /invalid/.test(s)), `${f}: ${text.slice(i - 30, i + 30)}`);
      letters++;
    });
  }
  assert(letters > 10000);
};

(async () => {
  let bad = 0;
  for (const [name, test] of Object.entries(tests)) {
    try {
      await test();
      console.log(`ok   ${name}`);
    } catch (e) {
      bad++;
      console.log(`BAD  ${name}\n${e.stack}`);
    }
  }
  fs.rmSync(folder, { recursive: true, force: true, maxRetries: 5 });
  process.exit(bad ? 1 : 0);
})();

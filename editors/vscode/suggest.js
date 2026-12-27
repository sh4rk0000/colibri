// What to propose while typing, and the tips under the mouse. Nothing here knows about VS Code.
"use strict";

const { kinds, outline, usedFile, importedFiles } = require("./outline");
const WORDS = require("./words.json");

const BASE = ["language", "functions", "list", "text", "map"];
const MODULES = Object.keys(WORDS).filter((k) => !BASE.includes(k));
const isName = (c) => c !== undefined && /[\p{L}\p{N}_]/u.test(c);
const nameOf = (use) => use.split("(")[0];
const ready = (list, kind) =>
  list.filter((w) => w.use).map((w) => ({ ...w, ours: true, name: nameOf(w.use), kind: kind || (w.use.includes("(") ? "function" : "variable") }));

const LANGUAGE = ready(WORDS.language, "word");
const FUNCTIONS = ready(WORDS.functions);
const METHODS = { list: ready(WORDS.list), text: ready(WORDS.text), map: ready(WORDS.map) };

// ------------------------------------------------------------------ what is in the files
// A place is what one file, or one module, gives: { items, things: { Name: its items }, imports }.

/** A module that comes with Colibri. */
function includedPlace(name) {
  const place = { items: [], things: {}, imports: {} };
  for (const item of ready(WORDS[name])) {
    item.home = place;
    if (item.of) (place.things[item.of] ||= []).push(item);
    else place.items.push(item);
  }
  return place;
}

/** `read(file)` gives the text of a file, or null. */
function filePlace(file, text, read, known = new Map()) {
  const place = { items: [], things: {}, imports: {}, outline: outline(text) };
  known.set(file, place);
  const seen = new Set([file]);
  const gather = (from, o) => {
    const item = (kind) => (x) => ({ ...x, kind, home: place, file: from });
    place.items.push(...o.functions.map(item("function")), ...o.things.map(item("thing")));
    place.items.push(...o.variables.filter((v) => !v.inside && !v.thing).map(item("variable")));
    for (const t of o.things) place.things[t.name] = [...t.fields.map(item("variable")), ...t.functions.map(item("function"))];
    for (const i of o.imports) place.imports[i.alias] = importedPlace(from, i.name, read, known);
    for (const u of o.uses) {
      const other = usedFile(from, u.name);
      if (seen.has(other)) continue;
      seen.add(other);
      const t = read(other);
      if (t !== null) gather(other, outline(t));
    }
  };
  gather(file, place.outline);
  return place;
}

function importedPlace(from, name, read, known) {
  if (MODULES.includes(name)) return includedPlace(name);
  for (const file of importedFiles(from, name)) {
    if (known.has(file)) return known.get(file);
    const text = read(file);
    if (text !== null) return filePlace(file, text, read, known);
  }
  return { items: [], things: {}, imports: {} };
}

// ------------------------------------------------------------------ what a value is
// { is: "list" | "text" | "map" | "number" | "bool" }, { is: "thing", items } or
// { is: "module", items }. null when we can't tell: then everything is proposed.

/** Reads `players[0].name` backwards from its end: { start, parts: [{ name | is, after }] }. */
function chain(text, what, end) {
  const code = (i) => what[i] === "c" || what[i] === "i";
  const parts = [];
  let i = end;
  for (;;) {
    const part = { after: [] }; // what follows the name: "(" or "["
    parts.unshift(part);
    while (i > 0 && code(i - 1) && ")]}".includes(text[i - 1])) {
      let depth = 0;
      let open = i - 1;
      for (; open >= 0; open--) {
        if (!code(open)) continue;
        if (")]}".includes(text[open])) depth++;
        else if ("([{".includes(text[open]) && --depth === 0) break;
      }
      if (open < 0) return null;
      const follows = open > 0 && (isName(text[open - 1]) || ")]".includes(text[open - 1]) || what[open - 1] === "t");
      i = open;
      if (!follows) {
        part.is = { "[": "list", "{": "map" }[text[open]] || "something";
        break;
      }
      part.after.unshift(text[open]);
    }
    if (!part.is && i > 0 && what[i - 1] === "t") {
      part.is = "text";
      while (i > 0 && !code(i - 1) && what[i - 1] !== "#") i--;
    }
    if (part.is) return { start: i, parts };
    const last = i;
    while (i > 0 && code(i - 1) && isName(text[i - 1])) i--;
    part.name = text.slice(i, last);
    if (!part.name || /^\d/.test(part.name)) return null;
    if (text[i - 1] !== "." || !code(i - 1)) return { start: i, parts };
    i--;
  }
}

/** The names that a line can use without a dot: [items of the function, of the thing, of the file]. */
function around(place, line) {
  const o = place.outline;
  if (line === undefined || !o) return [place.items];
  const has = (x) => x.line <= line && line <= x.end;
  const thing = o.things.find(has);
  const func = (thing ? thing.functions : o.functions).find(has);
  const item = (x) => ({ ...x, kind: "variable", home: place, at: line });
  const locals = func ? o.variables.filter((v) => v.inside && v.inside.line === func.line).map(item) : [];
  return [locals, thing ? place.things[thing.name] || [] : [], place.items, thing];
}

function given(gives, home) {
  if (!gives) return null;
  return home && home.things[gives] ? { is: "thing", items: home.things[gives] } : { is: gives };
}

function typeOfItem(item, called, depth) {
  if (item.kind === "thing") return called ? { is: "thing", items: item.home.things[item.name] || [] } : null;
  if (item.gives) return given(item.gives, item.home);
  return item.kind === "variable" && !called ? typeOfValue(item.value || "", item.home, item.at, depth + 1) : null;
}

function membersOf(type) {
  return !type ? [] : type.items || METHODS[type.is] || [];
}

function typeOfChain(c, place, line, depth) {
  let type = null;
  c.parts.forEach((part, i) => {
    const called = part.after[0] === "(";
    if (part.is) {
      type = { is: part.is };
    } else if (i > 0) {
      const item = membersOf(type).find((x) => x.name === part.name);
      type = item ? typeOfItem(item, called, depth) : null;
    } else {
      const [locals, fields, items, thing] = around(place, line);
      const item = [...locals, ...(fields || []), ...(items || []), ...FUNCTIONS].find((x) => x.name === part.name);
      if (part.name === "self" && thing) type = { is: "thing", items: fields };
      else if (item) type = typeOfItem(item, called, depth);
      else if (place.imports[part.name]) type = { is: "module", items: place.imports[part.name].items };
    }
    if (type && part.after.includes("[")) type = type.is === "text" ? type : null;
    if (type && type.is === "something") type = null;
  });
  return type;
}

function typeOfValue(value, place, line, depth) {
  if (!value || depth > 8) return null;
  const c = chain(value, kinds(value), value.length);
  if (c && c.start === 0) return typeOfChain(c, place, line, depth);
  if (/\sif\s/.test(value)) return null;
  if (/^(true|false|not)\b/.test(value)) return { is: "bool" };
  const first = { "[": "list", "{": "map", '"': "text", "'": "text" }[value.replace(/^parallel\s+/, "")[0]];
  return first ? { is: first } : /^-?\d/.test(value) ? { is: "number" } : null;
}

// ------------------------------------------------------------------ for the editor

/** What the cursor is on, or after: `name` starts at `start`, and `type` is what is before the dot. */
function look(text, offset, file, read) {
  const what = kinds(text);
  let start = offset;
  while (start > 0 && isName(text[start - 1])) start--;
  // on an empty line, the spaces say in which function we are: put a name there
  const place = filePlace(file, `${text.slice(0, offset)}${start === offset ? "_" : ""}${text.slice(offset)}`, read);
  const line = text.slice(0, offset).split("\n").length - 1;
  const dot = text[start - 1] === "." && what[start - 1] !== "t" && what[start - 1] !== "#";
  const c = dot && chain(text, what, start - 1);
  const code = "ci".includes(kinds(`${text.slice(0, start)}_`)[start]) && (!dot || c);
  return { start, place, line, dot, code, type: c ? typeOfChain(c, place, line, 0) : null };
}
/** When we don't know what is before the dot: everything that can be there. */
function anyMember(place) {
  const places = [place, ...Object.values(place.imports)];
  return [...METHODS.list, ...METHODS.text, ...METHODS.map, ...places.flatMap((p) => Object.values(p.things).flat())];
}

function once(items) {
  const seen = new Set();
  return items.filter((x) => x.name !== "_" && !seen.has(x.name) && seen.add(x.name));
}

/** The words to propose at `offset`, the closest ones first. */
function suggest(text, offset, file, read) {
  const at = look(text, offset, file, read);
  if (!at.code) return [];
  if (at.dot) return once(at.type ? membersOf(at.type) : anyMember(at.place));
  const before = text.slice(text.lastIndexOf("\n", at.start - 1) + 1, at.start);
  if (/^import\s+$/.test(before)) return MODULES.map(moduleItem);
  if (/\b(func|thing|for|as|catch)\s+$/.test(before)) return [];
  const [locals, fields, items] = around(at.place, at.line);
  const imports = Object.keys(at.place.imports).map((name) => importItem(at.place, name));
  return once([...locals, ...(fields || []), ...(items || []), ...imports, ...FUNCTIONS, ...LANGUAGE]);
}

function moduleItem(name) {
  return { ...WORDS[name][0], ours: true, name, use: name, kind: "module" };
}
function importItem(place, alias) {
  const from = place.outline.imports.find((i) => i.alias === alias);
  if (from && MODULES.includes(from.name)) return { ...moduleItem(from.name), name: alias, use: alias };
  return { name: alias, use: alias, kind: "module", what: from ? `The file or package \`${from.name}\`.` : "" };
}

/** What to say about the word at `offset`: { start, end, items }, or null. */
function explain(text, offset, file, read) {
  let end = offset;
  while (isName(text[end])) end++;
  const at = look(text, end, file, read);
  if (at.start === end || !at.code) return null;
  const name = text.slice(at.start, end);
  let items;
  if (at.dot) {
    items = (at.type ? membersOf(at.type) : anyMember(at.place)).filter((x) => x.name === name);
  } else {
    const [locals, fields, own] = around(at.place, at.line);
    items = [...locals, ...(fields || []), ...(own || [])].filter((x) => x.name === name).slice(0, 1);
    if (!items.length && at.place.imports[name]) items = [importItem(at.place, name)];
    if (!items.length) items = [...FUNCTIONS, ...LANGUAGE].filter((x) => x.name === name).slice(0, 1);
    const line = text.slice(text.lastIndexOf("\n", at.start - 1) + 1, at.start);
    if (/^import\s+$/.test(line) && MODULES.includes(name)) items = [moduleItem(name)];
  }
  items = items.filter((x) => x.what || x.kind !== "variable").slice(0, 3);
  return items.length ? { start: at.start, end, items } : null;
}

module.exports = { suggest, explain };

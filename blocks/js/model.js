// The program is a tree of blocks, the one of src/tree.rs, and nothing else: the page draws it,
// Colibri writes it as text. A tree never changes: each action makes a new one that shares
// all the blocks that didn't move. So undoing is only going back to the tree before.

import { CALLS, MODULES, gives, keyOf, paramAt, takes } from "./catalog.js";

let last = 0;
const LISTS = ["args", "body", "next"];

/** Gives a number to each block of a new tree. */
export function number(n) {
  n.id = ++last;
  for (const k of LISTS) n[k]?.forEach(number);
  return n;
}
/** A copy with other numbers. */
export const fresh = n => number(structuredClone(n));
export const make = (kind, text, args) => ({ id: ++last, kind, ...text !== undefined && { text }, ...args && { args } });
export const program = body => ({ id: 0, kind: "program", body });

// ---- where things are

const places = new WeakMap();
/** id -> { node, parent, key, index } for a whole tree. */
export function map(root) {
  let m = places.get(root);
  if (m) return m;
  m = new Map([[root.id, { node: root }]]);
  const go = n => { for (const key of LISTS) n[key]?.forEach((c, index) => { m.set(c.id, { node: c, parent: n, key, index }); go(c); }); };
  go(root);
  places.set(root, m);
  return m;
}
export const place = (root, id) => map(root).get(id);
export const isValue = (root, id) => place(root, id)?.key === "args";
/** The line that a value is in. */
export function lineOf(root, id) {
  let p = place(root, id);
  while (p?.key === "args") p = place(root, p.parent.id);
  return p?.node;
}
export function inside(root, id, outer) {
  for (let p = place(root, id); p; p = p.parent && place(root, p.parent.id)) if (p.node.id === outer) return true;
  return false;
}
export function each(n, f) {
  f(n);
  for (const k of LISTS) n[k]?.forEach(c => each(c, f));
}

// ---- changes

/** A block with some parts replaced. Its own text is forgotten when it is not true any more. */
function renew(n, parts) {
  const out = { ...n, ...parts };
  if (["kind", "text", "args", "names"].some(k => k in parts)) delete out.src;
  for (const k of LISTS) if (out[k] && !out[k].length) delete out[k];
  return out;
}
/** The tree with another block at the place of `id`: `f` gives it, or a list of blocks. */
export function change(root, id, f) {
  const p = place(root, id);
  if (!p) return root;
  if (!p.parent) return f(p.node);
  const now = [f(p.node)].flat(), list = p.parent[p.key];
  return change(root, p.parent.id, parent => renew(parent, { [p.key]: [...list.slice(0, p.index), ...now, ...list.slice(p.index + 1)] }));
}
export const set = (root, id, parts) => change(root, id, n => renew(n, parts));
export const insert = (root, id, key, index, nodes) => change(root, id, n => renew(n, { [key]: [...(n[key] ?? []).slice(0, index), ...nodes, ...(n[key] ?? []).slice(index)] }));

/** What fills a place when its block goes away. */
export function filler(parent, index) {
  if (parent.kind === "join") return null;
  const type = takes(parent, index), call = CALLS.get(keyOf(parent)), start = call?.params[paramAt(parent, index)]?.start;
  if (type === "yes") return make("bool", "true");
  if (type === "text" || type === "any" && ["print", "write"].includes(parent.text)) return make("text", start?.startsWith("\"") ? start.slice(1, -1) : "");
  if (type === "color" || type === "shade") return make("text", "red");
  if (type === "key") return make("text", "space");
  if (type === "list") return make("list");
  if (type === "target") return make("name", "x");
  return make("number", "0");
}
/** Takes a block away. A place for a value is never left empty. */
export function remove(root, id) {
  const p = place(root, id);
  if (!p?.parent) return root;
  if (p.key !== "args" || p.parent.kind === "list" || p.parent.kind === "case" && p.parent.args.length > 1) return change(root, id, () => []);
  const fill = filler(p.parent, p.index);
  if (fill) return change(root, id, () => fill);
  return set(root, p.parent.id, { args: joined(p.parent.args.filter(a => a.id !== id)) });
}
/** The parts of a text: two pieces of letters side by side are one. */
export function joined(parts) {
  const out = [];
  for (const p of parts) {
    const before = out.at(-1);
    if (p.kind === "part" && before?.kind === "part") out[out.length - 1] = { ...before, text: before.text + p.text };
    else out.push(p);
  }
  return out;
}
/** A text with values inside becomes a simple text again when there are none. */
export const simple = n => n.kind === "join" && n.args.every(a => a.kind === "part") ? make("text", n.args.map(a => a.text).join("")) : n;

// ---- names

/** What the program defines: variables with their kind, functions, things, modules. */
const known = new WeakMap();
export function names(root) {
  let all = known.get(root);
  if (all) return all;
  all = { variables: new Map(), functions: new Map(), things: new Map(), modules: new Set() };
  const variable = (n, kind) => { if (!all.variables.has(n) || all.variables.get(n) === "any") all.variables.set(n, kind); };
  const go = (n, thing) => {
    if (n.kind === "import") all.modules.add(n.text.match(/(?:as\s+)?([\p{L}\d_]+)"?$/u)?.[1] ?? n.text);
    if (n.kind === "set" && n.args[0].kind === "name") variable(n.args[0].text, n.args[1].kind === "call" && /^\p{Lu}/u.test(n.args[1].text) ? n.args[1].text : gives(n.args[1]));
    if (n.kind === "swap") n.args.slice(0, n.args.length / 2).forEach(a => a.kind === "name" && variable(a.text, "any"));
    if (n.kind === "for") n.names.forEach((x, i) => variable(x, n.args[0]?.kind === "to" || n.names.length > 1 && !i ? "number" : "any"));
    if (n.kind === "catch" && n.text) variable(n.text, "text");
    if (n.kind === "func") {
      n.names?.forEach(p => variable(p, "any"));
      let value = false;
      each(n, x => { value ||= x.kind === "return" && !!x.args; });
      const f = { name: n.text, params: n.names ?? [], starts: n.args ?? [], value, thing: thing?.text };
      thing ? all.things.get(thing.text).functions.push(f) : all.functions.set(n.text, f);
    }
    if (n.kind === "thing") all.things.set(n.text, { name: n.text, values: (n.body ?? []).filter(b => b.kind === "has"), functions: [] });
    n.body?.forEach(b => go(b, n.kind === "thing" ? n : undefined));
    n.next?.forEach(b => go(b));
  };
  root.body.forEach(b => go(b));
  known.set(root, all);
  return all;
}
/** Changes a name everywhere. `what`: "variable", "function" (or thing), "field" (a value of a thing). */
export function rename(root, what, from, to) {
  const value = what === "function" && !names(root).variables.has(from); // its name without ( )
  const go = n => {
    let parts = null;
    const put = p => { parts = { ...parts, ...p }; };
    for (const k of LISTS) {
      const now = n[k]?.map(go);
      if (now?.some((c, i) => c !== n[k][i])) put({ [k]: now });
    }
    const mine = n.text === from && (what === "variable" ? n.kind === "name" || n.kind === "catch" : what === "field" ? ["has", "dot", "name"].includes(n.kind) : ["call", "func", "thing"].includes(n.kind) || value && n.kind === "name" || n.kind === "method" && !MODULES.includes(n.args[0].text));
    if (mine) put({ text: to });
    if (what === "variable" && ["for", "each", "func", "global"].includes(n.kind) && n.names?.includes(from)) put({ names: n.names.map(x => x === from ? to : x) });
    return parts ? renew(n, parts) : n;
  };
  return go(root);
}

// ---- new blocks

/** The modules and the first values that these blocks need, when the program doesn't have them.
 *  `kit.starts` knows the first value of the names of the examples. */
export function prepare(root, nodes, kit) {
  const all = names(root), mine = names(program(nodes)), wanted = new Set(), modules = new Set();
  const want = name => { if (kit.starts.has(name) && !all.variables.has(name)) wanted.add(name); };
  for (const n of nodes) {
    each(n, x => {
      if (x.kind === "method" && x.args[0].kind === "name" && MODULES.includes(x.args[0].text)) modules.add(x.args[0].text);
      if (x.kind === "name" && !mine.variables.has(x.text)) want(x.text);
      if (x.kind === "change" && x.args[0].kind === "name") want(x.args[0].text);
      if (x.kind === "global") x.names.forEach(want);
    });
    // `name = ui.field(name)` reads it before giving it a value
    if (n.kind === "set" && n.args[0].kind === "name") each(n.args[1], x => { if (x.kind === "name" && x.text === n.args[0].text) want(x.text); });
  }
  return {
    imports: [...modules].filter(m => !all.modules.has(m) && !mine.modules.has(m)).map(m => make("import", m)),
    starts: [...wanted].map(w => fresh(kit.starts.get(w))),
  };
}
/** The names of an example become those that the program already has, if they hold the same thing. */
export function suit(root, nodes, kit) {
  const all = names(root), mine = names(program(nodes));
  for (const [name, start] of kit.starts) {
    if (all.variables.has(name) || mine.variables.has(name)) continue;
    const other = [...all.variables].findLast(([v, kind]) => kind === gives(start.args[1]) && !mine.variables.has(v));
    if (other) nodes = nodes.map(n => rename(n, "variable", name, other[0]));
  }
  return nodes;
}
/** Where what a program needs goes: after its first comments and its imports. */
export function top(root) {
  const last = root.body.findLastIndex(n => n.kind === "import" || n.kind === "use");
  if (last >= 0) return last + 1;
  const first = root.body.findIndex(n => n.kind !== "note");
  return first < 0 || root.body[first]?.gap || first === 0 ? Math.max(first, 0) : 0;
}

// ---- text -> blocks: what didn't change keeps its number, so nothing blinks

const same = (a, b) => a === b || !!a && !!b && typeof a === "object" && typeof b === "object" && Array.isArray(a) === Array.isArray(b)
  && [...new Set([...Object.keys(a), ...Object.keys(b)])].every(k => k === "id" || same(a[k], b[k]));

export function adopt(now, old) {
  if (same(now, old)) return old;
  const out = { ...now, id: now.kind === old.kind ? old.id : ++last };
  for (const k of LISTS) if (now[k]) out[k] = adoptList(now[k], old[k] ?? []);
  return out;
}
function adoptList(now, old) {
  let a = 0, z = 0;
  while (a < now.length && a < old.length && same(now[a], old[a])) a++;
  while (z < now.length - a && z < old.length - a && same(now.at(-1 - z), old.at(-1 - z))) z++;
  return now.map((n, i) => {
    if (i < a) return old[i];
    if (i >= now.length - z) return old[old.length - now.length + i];
    return i < old.length - z ? adopt(n, old[i]) : number(n);
  });
}

// ---- the program that the page shows, with what was before

export class Store {
  constructor(show) { Object.assign(this, { show, root: program([]), past: [], future: [], selected: 0, reason: "" }); }
  /** `reason`: two changes in a row for the same reason are undone together. */
  commit(root, { select = this.selected, reason = "" } = {}) {
    if (root === this.root) return;
    if (!reason || reason !== this.reason) this.past.push([this.root, this.selected]);
    if (this.past.length > 300) this.past.shift();
    this.future = [];
    this.reason = reason;
    this.put(root, select);
  }
  put(root, select) {
    this.root = root;
    this.selected = place(root, select) ? select : 0;
    this.show();
  }
  /** Another program: there is nothing to undo any more. */
  open(root) { this.past = []; this.future = []; this.reason = ""; this.put(root, 0); }
  undo() { this.go(this.past, this.future); }
  redo() { this.go(this.future, this.past); }
  go(from, to) {
    const before = from.pop();
    if (!before) return;
    to.push([this.root, this.selected]);
    this.reason = "";
    this.put(...before);
  }
}

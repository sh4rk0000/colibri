// Draws a tree. A block that didn't change keeps its element, so only what moved is made again.

import { familyOf, gives, isLine, keyOf, paramAt, takes, COLORS, SHADES } from "./catalog.js";
import { names } from "./model.js";
import { el } from "./ui.js";

const CAN_HOLD = new Set(["if", "elif", "else", "while", "repeat", "for", "func", "thing", "try", "catch", "case"]);
export const holds = n => CAN_HOLD.has(n.kind);
/** The colors of `game`, as it paints them. */
export const PAINT = { black: "#000000", white: "#ffffff", red: "#ff4d4d", green: "#2ecc71", blue: "#3b82f6", yellow: "#ffd93d", orange: "#ff9f43", pink: "#ff6bb5", purple: "#9b5de5", cyan: "#22d3ee", gray: "#8b949e", brown: "#8d5a34" };

let words, version = 0, defined;
const made = new WeakMap(), owners = new WeakMap(); // block -> element, element -> block
export function speak(w) { words = w; version++; }

/** Draws the lines of `root` inside `box`. */
export function draw(root, box) {
  learn(root);
  fill(box, (root.body ?? []).map(n => line(n)));
}
/** What the program defines: the names of the values of a function are written in its calls. */
export function learn(root) {
  const now = names(root), print = JSON.stringify([...now.functions.values(), ...now.things.values()].map(f => [f.name, f.params, f.values?.map(v => v.text), f.functions?.map(g => [g.name, g.params])]).concat([...now.modules]));
  if (print !== defined?.print) version++;
  defined = { print, ...now };
}
/** A block alone, for the list of blocks. */
export const single = n => n.kind && (n.value ? value(n, "any") : line(n));

/** Puts these elements in a box, touching only those that are not at their place. */
function fill(box, list) {
  list.forEach((e, i) => { if (box.children[i] !== e) box.insertBefore(e, box.children[i] ?? null); });
  while (box.children.length > list.length) box.lastElementChild.remove();
}

function keep(n, type, draw) {
  const old = made.get(n);
  if (old?.version === version && old.type === type) {
    // it goes in a new element: those where it was are not whole any more, if they ever come back
    for (let p = old.e.parentElement; p; p = p.parentElement) if (made.get(owners.get(p))?.e === p) made.delete(owners.get(p));
    return old.e;
  }
  const e = draw();
  made.set(n, { e, type, version });
  owners.set(e, n);
  return e;
}

// ---- lines

function line(n) {
  return keep(n, "line", () => {
    if (n.kind === "note") return el("div.line.paper", { data: { id: n.id, line: 1 }, role: "treeitem", id: "b" + n.id }, bar(n, el("span.wrote", { data: { act: "note" } }, n.text.replace(/^# ?/gm, "") || words.ui.comment + "…")));
    if (n.kind === "code") return el("div.line.f-code", { data: { id: n.id, line: 1 }, role: "treeitem", id: "b" + n.id }, bar(n, el("span.word", {}, words.blocks.code), el("pre.raw", { data: { act: "code" } }, n.text || " ")));
    const e = el("div.line.f-" + familyOf(n), { data: { id: n.id, line: 1 }, role: "treeitem", id: "b" + n.id });
    if (n.gap) e.classList.add("gap");
    if (!holds(n) && n.kind !== "match") { e.append(bar(n, ...label(n, true))); return e; }
    e.classList.add("holds");
    for (const part of [n, ...n.next ?? []]) {
      const head = bar(part, ...label(part));
      if (part !== n) { head.dataset.id = part.id; head.id = "b" + part.id; }
      if (part.kind === "match") { e.append(head); continue; } // its lines are under its values
      const list = el("div.list", { data: { of: part.id }, role: "group" }, ...(part.body ?? []).map(line));
      if (!part.body) list.append(el("span.hint", { "aria-hidden": "true" }, words.ui.empty));
      e.append(head, el("div.mid", {}, list));
    }
    e.append(el("div.foot", {}, ...n.kind === "match" ? [plus(n, "case", "+ " + words.blocks.case)] : [], ...["if", "match"].includes(n.kind) && n.next?.at(-1)?.kind !== "else" ? [plus(n, "else", "+ " + words.blocks.else)] : []));
    return e;
  });
}
function bar(n, ...inside) {
  const b = el("div.bar", {}, ...tie(inside));
  const says = [...n.over ?? [], ...n.src ? [] : n.inner ?? [], n.note].filter(Boolean).map(t => t.replace(/^# ?/, "")).join("\n");
  return el("div.row", {}, b, says && el("span.said", { data: { act: "said", id: n.id } }, says));
}
/** A long block goes on several lines, but never before a comma or a +, nor after a sign: a
 *  condition goes on before "and". */
function tie(list) {
  const out = [];
  for (const e of list) {
    if (!e) continue;
    const before = out.at(-1);
    if (before && (e.matches(".tight,.plus") || before.classList.contains("sign"))) out[out.length - 1] = el("span.tied", {}, before, e);
    else out.push(e);
  }
  return out;
}
const word = t => el("span.word" + (t.startsWith(",") ? ".tight" : ""), {}, t);
const plus = (n, what, text = "+") => el("button.plus", { type: "button", tabindex: -1, data: { act: "plus", what, for: n.id }, "aria-label": { else: words.ui.addElse, case: words.ui.addCase }[what] ?? words.ui.addValue }, text);
const chip = (text, act, data = {}) => el("span.chip", { data: { act, ...data } }, text);

// ---- what is written on a block

/** The words of a block, or nothing for what the program or another file makes. The things that a
 *  module gives have words only when the program uses it: "web:.answer". */
function saying(n, line) {
  const w = words.blocks, from = n.kind === "method" ? 1 : 0, count = (n.args?.length ?? 0) - from, owner = from && n.args[0].kind === "name" && n.args[0].text;
  let key = keyOf(n);
  if (n.kind === "catch" && n.text) return w[key];
  if (owner && defined?.modules.has(owner)) key = owner + "." + n.text; // a package too
  const bare = n.names?.length ? "" : `/${count}`, exact = k => (line ? w[k + "!"] : undefined) ?? w[k + bare] ?? w[k];
  if (from && key.startsWith(".")) {
    if ([...defined?.things.values() ?? []].some(x => x.functions.some(f => f.name === n.text))) return;
    for (const m of defined?.modules ?? []) { const its = exact(m + ":" + key); if (its) return its; }
  }
  return exact(key) ?? (n.kind === "change" ? w.change : undefined);
}
function label(n, line = false) {
  const key = keyOf(n), w = words.blocks, args = n.args ?? [];
  switch (n.kind) {
    case "func": return [word(w.func), chip(n.text, "define"), ...params(n), plus(n, "name")];
    case "thing": return [word(w.thing), chip(n.text, "define")];
    case "import": return [word(w.import), chip(n.text.replace(/"/g, ""), "module"), words.modules[n.text] && el("span.word.quiet-word", {}, `(${words.modules[n.text]})`)];
    case "use": return [word(w.use), chip(n.text.replace(/"/g, ""), "module")];
    case "swap": return [word(w.swap), ...comma(n, args.slice(0, args.length / 2), 0), word("="), ...comma(n, args.slice(args.length / 2), args.length / 2)];
    case "op": return [place(n, 0), sign(n, n.text), place(n, 1)];
    case "chain": return args.flatMap((_, i) => [i > 0 && sign(n, n.names[i - 1], i - 1), place(n, i)]);
    case "case": return [word(w.case), ...comma(n, args, 0), plus(n, "arg")];
    case "list": return [word(w.list), ...comma(n, args, 0), plus(n, "arg")];
    case "map": return [word(w.map), ...pairs(n), plus(n, "arg")];
    case "name": return [word(n.text)];
    case "self": return [word(w.self)];
  }
  const text = saying(n, line);
  if (!text) return call(n);
  // the value that goes at %1, %2...
  const at = new Map();
  args.forEach((_, i) => {
    if (n.kind === "method" && i === 0) return at.set(0, 0);
    const p = ["call", "method"].includes(n.kind) ? paramAt(n, i) : i;
    at.set(p < 0 ? 100 + i : p + 1, i); // 100: a value with a name that has no place in the words
  });
  if (!text.includes("%0")) at.delete(0); // the module: it is already in the words
  const out = [];
  const go = t => {
    for (const [, inside, hole, letters] of t.matchAll(/\[([^\]]*)\]|%(\d|n|s|f)|([^%[]+)/g)) {
      if (inside !== undefined) { if ([...inside.matchAll(/%(\d)/g)].every(m => at.has(+m[1]))) go(inside); }
      else if (hole === "n") out.push(...(n.names ?? [n.text]).flatMap((x, i) => [i > 0 && word(","), chip(x, n.kind === "has" ? "define" : "named", { index: i })]));
      else if (hole === "s") out.push(sign(n, n.text));
      else if (hole === "f") out.push(chip(n.text, "field"));
      else if (hole) { if (at.has(+hole)) { out.push(place(n, at.get(+hole))); at.delete(+hole); } }
      else if (letters.trim()) out.push(word(letters.trim()));
    }
  };
  go(text);
  if (["call", "method", "invoke"].includes(n.kind)) {
    const more = [...at.values()].sort((a, b) => a - b);
    out.push(...more.flatMap(i => [word(n.names?.[i] ? ", " + (words.options[n.names[i]] ?? n.names[i]) : ","), place(n, i)]));
    if (key === "print" || key === "write") out.push(plus(n, "arg"));
  }
  return out;
}
const comma = (n, list, from) => list.flatMap((_, i) => [i > 0 && word(","), place(n, from + i)]);
const pairs = n => n.args?.flatMap((_, i) => [i > 0 && word(i % 2 ? "→" : ","), place(n, i)]) ?? [];
const sign = (n, s, index = 0) => el("span.sign", { data: { act: "sign", index } }, words.signs[s] ?? s);

function params(n) {
  const list = n.names ?? [], bare = list.length - (n.args?.length ?? 0);
  return list.flatMap((p, i) => [chip(p, "param", { index: i }), ...i >= bare ? [word("="), place(n, i - bare)] : []]);
}
/** A function of the program, or one that Blockibri doesn't know: its name and its values. */
function call(n) {
  const args = n.args ?? [], out = [], from = n.kind === "method" ? 1 : 0;
  let its;
  if (n.kind === "call") its = defined?.functions.get(n.text)?.params ?? defined?.things.get(n.text)?.values.map(v => v.text);
  else its = [...defined?.things.values() ?? []].flatMap(t => t.functions).find(f => f.name === n.text)?.params;
  if (from) out.push(place(n, 0));
  out.push(el("span.word.strong", {}, n.text));
  args.forEach((_, i) => {
    if (i < from) return;
    const name = n.names?.[i] || its?.[i - from];
    if (name || i > from) out.push(el("span.word.quiet-word", {}, name ?? ","));
    out.push(place(n, i));
  });
  if ((its?.length ?? 0) > args.length - from) out.push(plus(n, "arg"));
  return out;
}

// ---- values

function place(n, i) {
  const type = takes(n, i), e = value(n.args[i], type);
  return e;
}
export function value(n, type) {
  return keep(n, type, () => {
    const data = { id: n.id, takes: type }, about = { data, id: "b" + n.id, role: "treeitem" };
    if (n.kind === "number") return el("span.slot.number", { ...about, data: { ...data, act: "type" } }, n.text);
    if (n.kind === "bool") return el("span.slot.bool", { ...about, data: { ...data, act: "bool" } }, words[n.text === "true" ? "yes" : "no"]);
    if (n.kind === "text") {
      const paint = type === "color" && (PAINT[n.text] ?? (/^#([\da-f]{6}|[\da-f]{8})$/i.test(n.text) ? n.text : ""));
      if (paint) return el("span.slot.color", { ...about, data: { ...data, act: "color" }, title: words.values[n.text] ?? n.text, "aria-label": words.values[n.text] ?? n.text }, el("i", { style: `background:${paint}` }));
      if (["key", "look", "align", "side", "shade", "file", "sound", "color"].includes(type)) return el("span.slot.menu", { ...about, data: { ...data, act: "choose" } }, (type === "key" ? words.keys[n.text] : ["file", "sound"].includes(type) ? undefined : words.values[n.text]) ?? (n.text || "…"));
      return el("span.slot.text", { ...about, data: { ...data, act: "type" } }, n.text.length > 400 ? n.text.slice(0, 400) + "…" : n.text);
    }
    if (n.kind === "join") return el("span.slot.join", about, ...letters(n.args));
    if (n.kind === "name" && type === "target") return el("span.value.var.f-variables", { ...about, data: { ...data, act: "variable" } }, word(n.text));
    const shape = n.kind === "op" && (n.text === "and" || n.text === "or") ? "flow." + n.text : gives(n) === "yes" ? "leaf" : "pill";
    const family = n.kind === "name" && defined?.functions.has(n.text) && !defined.variables.has(n.text) ? "functions" : familyOf(n); // a function given as a value
    return el(`span.value.${shape}.f-${family}${n.kind === "name" ? ".var" : ""}`, { ...about, data: { ...data, ...n.kind === "name" && { act: "variable" } } }, ...tie(label(n)));
  });
}

/** The parts of a text with values inside. Between two values there is a place to write. */
function letters(parts) {
  const out = [], gap = i => el("span.letters", { data: { act: "part", gap: i } });
  parts.forEach((a, i) => {
    if (a.kind !== "part") { if (parts[i - 1]?.kind !== "part") out.push(gap(i)); out.push(value(a, "any")); }
    else out.push(el("span.letters", { data: { act: "part", index: i } }, a.text));
  });
  if (parts.at(-1)?.kind !== "part") out.push(gap(parts.length));
  return out;
}

/** Can this block go in that place? */
export function fits(n, type) {
  if (isLine(n)) return false;
  if (type === "target") return ["name", "dot", "at"].includes(n.kind);
  const what = gives(n);
  if (type === "yes") return what === "yes" || what === "any";
  if (type === "number") return !["yes", "text", "list", "map"].includes(what);
  if (type === "list") return ["list", "map", "text", "any"].includes(what);
  return true;
}
export { COLORS, SHADES };

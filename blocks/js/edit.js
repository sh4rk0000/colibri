// Changing what is written in a block: typing in it, choosing in a list, and the menu of a block.

import { CALLS, COLORS, KEYS, MODULES, SHADES, SIGN_GROUPS, WORDS, keyOf, paramAt } from "./catalog.js";
import { PAINT } from "./draw.js";
import * as M from "./model.js";
import { $, askName, close, el, keyName, menu, popup, settle, t } from "./ui.js";

let app;
export const start = a => { app = a; };
const root = () => app.store.root;
const nodeOf = id => M.place(root(), id)?.node;
const elementOf = id => document.getElementById("b" + id);
const put = (id, parts) => app.store.commit(M.set(root(), id, parts));
const swap = (id, n) => app.store.commit(M.change(root(), id, () => n), { select: n.id });

// ---- names

const LETTERS = /^[\p{L}_][\p{L}\p{N}_]*$/u;
/** Why this can't be a name, or nothing. */
export function wrongName(v, { taken = [] } = {}) {
  if (!LETTERS.test(v)) return t("badName");
  if (WORDS.includes(v)) return t("wordName");
  if (taken.includes(v) || CALLS.has(v)) return t("takenName");
}
/** "my score" -> "my_score": children write spaces. */
const nameFrom = v => v.trim().replace(/[\s'’-]+/g, "_");
export const newName = (anchor, title, start, taken, done) => askName(anchor, title, start, v => wrongName(nameFrom(v), { taken }), v => done(nameFrom(v)));
const allNames = () => { const a = M.names(root()); return [...a.variables.keys(), ...a.functions.keys(), ...a.things.keys()]; };
function renameIt(anchor, what, from, extra = r => r) {
  newName(anchor, t("name"), from, allNames().filter(n => n !== from), to => to !== from && app.store.commit(extra(M.rename(root(), what, from, to), to)));
}

// ---- typing in a block

let typing = null;
export const isTyping = () => !!typing;
export const stopTyping = () => typing?.blur();

/** An input in the place of `e`. `done(text)` is called when it changed. */
function typeIn(e, text, done, { lines = false, chips = [] } = {}) {
  const long = lines || text.includes("\n"), input = el(long ? "textarea.typing" : "input.typing", { spellcheck: "false", autocapitalize: "off", autocomplete: "off", "aria-label": t("value") });
  const before = [...e.childNodes];
  const size = () => {
    const rows = input.value.split("\n");
    input.style.width = Math.max(2, ...rows.map(r => [...r].length + 1)) + (long ? 2 : .5) + "ch";
    if (long) input.rows = rows.length;
  };
  input.value = text;
  e.replaceChildren(input);
  e.classList.add("open");
  size();
  let over = false, chooser = null;
  const finish = ok => {
    if (over) return;
    over = true;
    typing = null;
    if (chooser?.isConnected) close();
    const v = input.value;
    e.classList.remove("open");
    e.replaceChildren(...before);
    if (ok && v !== text) done(v);
    app.typed();
  };
  input.oninput = size;
  input.onblur = () => finish(true);
  input.onkeydown = k => {
    k.stopPropagation();
    if (k.key === "Escape") { k.preventDefault(); finish(false); $("canvas").focus({ preventScroll: true }); }
    else if (k.key === "Enter" && !(long && k.shiftKey) && !(lines && !k.ctrlKey && !k.metaKey)) { k.preventDefault(); finish(true); $("canvas").focus({ preventScroll: true }); if (k.ctrlKey || k.metaKey) app.run(); }
    else if (k.key === "Tab") { k.preventDefault(); finish(true); app.nextPlace(k.shiftKey); }
  };
  if (chips.length) chooser = popup(e, box => {
    box.classList.add("chips");
    box.onpointerdown = p => p.preventDefault(); // the input keeps the focus
    box.append(el("small", {}, t("places")), ...chips.map(([text, look, act]) => el("button." + look, { type: "button", tabindex: -1, onclick() { finish(false); act(); } }, text)));
  });
  typing = input;
  input.focus({ preventScroll: true });
  input.select();
  e.scrollIntoView({ block: "nearest", inline: "nearest" });
  settle();
}

const NUMBER = /^-?\d[\d_ ]*([.,]\d+)?$/;
const numberFrom = v => v.replace(/ /g, "").replace(",", ".");
/** What somebody typed, as a block: a number, a variable, a calculation, or else a text. */
async function valueFrom(v, type, old) {
  v = v.trim();
  if (old.kind === "number") {
    if (NUMBER.test(v)) return M.make("number", numberFrom(v));
    if (v === "") return M.make("number", "0");
    if (M.names(root()).variables.has(v)) return M.make("name", v);
    const { tree } = await app.engine.read(`x = ${v}\n`), n = tree?.[0]?.args?.[1];
    if (n && n.kind !== "name") return M.number(n);
  }
  return M.make("text", v);
}
/** "Hello {name}" -> a text with a value inside. */
async function textFrom(v, old) {
  if (/\{[^{}\s][^{}]*\}/.test(v)) {
    const { tree } = await app.engine.read(`x = "${v.replace(/\\/g, "\\\\").replace(/"/g, "\\\"").replace(/\n/g, "\\n")}"\n`), n = tree?.[0]?.args?.[1];
    if (n?.kind === "join") return M.number({ ...n, ...old.long && { long: true } });
  }
  return { ...M.make(old.kind === "part" ? "part" : "text", v), ...old.long && { long: true } };
}
const fitting = (type, kind) => type === "any" || type === "target" || kind === "any" || kind === type || type === "text";

function typeValue(e, n) {
  const type = e.dataset.takes, chips = [];
  if (n.kind === "number" && type === "any") chips.push(["“ ”", "quote", () => swap(n.id, M.make("text", n.text))]);
  if (n.kind === "text" && type === "any" && NUMBER.test(n.text)) chips.push([n.text, "digits", () => swap(n.id, M.make("number", numberFrom(n.text)))]);
  for (const [name, kind] of M.names(root()).variables) if (chips.length < 9 && fitting(type, kind)) chips.push([name, "var", () => swap(n.id, M.make("name", name))]);
  typeIn(e, n.text, async v => {
    const now = n.kind === "number" ? await valueFrom(v, type, n) : await textFrom(v, n);
    if (nodeOf(n.id)) swap(n.id, { ...now, id: n.id });
  }, { chips });
}
function typePart(e, owner) {
  const at = e.dataset.index, index = +(at ?? e.dataset.gap), old = at === undefined ? M.make("part", "") : owner.args[index];
  typeIn(e, old.text, async v => {
    const now = await textFrom(v, old), parts = now.kind === "join" ? now.args : [now];
    const args = M.joined([...owner.args.slice(0, index), ...parts, ...owner.args.slice(at === undefined ? index : index + 1)]).filter(p => p.kind !== "part" || p.text);
    app.store.commit(M.change(root(), owner.id, n => { const { src, ...rest } = n; return { ...M.simple({ ...rest, args }), id: n.id }; }));
  });
}

// ---- choosing

function chooseColor(e, n) {
  popup(e, (box, shut) => {
    box.classList.add("paints");
    const pick = c => { shut(); swap(n.id, { ...M.make("text", c), id: n.id }); };
    box.append(...COLORS.map(c => el("button.paint" + (c === n.text ? ".on" : ""), { type: "button", title: app.words.values[c], "aria-label": app.words.values[c], style: `--p:${PAINT[c]}`, onclick: () => pick(c) })));
    const other = el("input", { type: "color", value: PAINT[n.text] ?? (/^#[\da-f]{6}$/i.test(n.text) ? n.text : "#00b894") });
    other.onchange = () => pick(other.value);
    box.append(el("label.other", {}, t("otherColor"), other));
    arrows(box, 6);
  });
}
/** The arrows go from one button to the next in a grid. */
function arrows(box, columns) {
  const list = [...box.querySelectorAll("button")];
  box.onkeydown = e => {
    const i = list.indexOf(document.activeElement), to = { ArrowRight: i + 1, ArrowLeft: i - 1, ArrowDown: i + columns, ArrowUp: i - columns }[e.key];
    if (to !== undefined) { e.preventDefault(); list[Math.max(0, Math.min(list.length - 1, to))]?.focus(); }
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); }
  };
  requestAnimationFrame(() => (box.querySelector(".on") ?? list[0])?.focus({ preventScroll: true }));
}
function choose(e, n) {
  const type = e.dataset.takes, pick = v => swap(n.id, { ...M.make("text", v), id: n.id });
  if (type === "key") return popup(e, (box, shut) => {
    box.classList.add("keys");
    box.append(...KEYS.map(k => el("button" + (app.words.keys[k] ? ".wide" : "") + (k === n.text ? ".on" : ""), { type: "button", onclick() { shut(); pick(k); } }, app.words.keys[k] ?? k)));
    arrows(box, 9);
  });
  const files = app.files.filter(f => type === "sound" ? /\.wav$/i.test(f) : /\.(png|jpe?g)$/i.test(f));
  const list = { shade: SHADES, look: ["light", "dark"], align: ["left", "center", "right"], side: ["left", "middle", "right"], color: COLORS }[type] ?? files;
  const own = [t("typed") + "…", () => typeIn(elementOf(n.id), n.text, pick)];
  if (!list.length) return own[1]();
  menu(e, [...list.map(v => [list === files ? v : app.words.values[v], () => pick(v), { on: v === n.text, color: type === "shade" ? PAINT[v] : undefined }]), ...list === files ? [null, own] : []]);
}
function chooseSign(e, n) {
  const index = +e.dataset.index, now = n.kind === "chain" ? n.names[index] : n.text, group = SIGN_GROUPS.find(g => g.includes(now)) ?? [now];
  const pick = s => n.kind === "chain" ? put(n.id, { names: n.names.map((x, i) => i === index ? s : x) }) : put(n.id, { text: s });
  menu(e, group.map(s => [app.words.signs[s] ?? s, () => pick(s), { on: s === now }]));
}
function chooseVariable(e, n) {
  const all = M.names(root()), type = e.dataset.takes;
  menu(e, [
    ...[...all.variables].filter(([, kind]) => fitting(type, kind)).map(([v]) => [v, () => put(n.id, { text: v }), { on: v === n.text }]), null,
    [t("newVariable"), () => newVariable(e, v => put(n.id, { text: v }), type === "target")],
    all.variables.has(n.text) && [t("renameAll", n.text), () => renameIt(elementOf(n.id) ?? e, "variable", n.text)],
  ]);
}
/** A new variable starts at the top of the program, except when the block itself gives it a value. */
export function newVariable(anchor, done, plain = false) {
  newName(anchor, t("newVariable").replace("…", ""), "", allNames(), name => {
    if (!plain) app.store.commit(M.insert(root(), 0, "body", M.top(root()), [M.make("set", undefined, [M.make("name", name), M.make("number", "0")])]));
    done?.(name);
  });
}
function chooseField(e, n) {
  const fields = [...new Set([...M.names(root()).things.values()].flatMap(x => x.values.map(v => v.text)))];
  const other = [t("typed") + "…", () => newName(elementOf(n.id), t("name"), n.text, [], v => put(n.id, { text: v }))];
  fields.length ? menu(e, [...fields.map(f => [f, () => put(n.id, { text: f }), { on: f === n.text }]), null, other]) : other[1]();
}

// ---- + and −

function start0(type, text) {
  if (text) return text === "true" || text === "false" ? M.make("bool", text) : text.startsWith("\"") ? M.make("text", text.slice(1, -1)) : M.make("number", text);
  return { yes: M.make("bool", "true"), text: M.make("text", ""), list: M.make("list") }[type] ?? M.make("number", "0");
}
function more(id, what) {
  const n = nodeOf(id), args = n.args ?? [];
  if (what === "else" || what === "case") return addPart(id, what);
  if (what === "name") {
    const taken = [...n.names ?? [], ...allNames()], name = ["a", "b", "c", "d", "e", "f", "g", "h"].find(x => !taken.includes(x)) ?? "x" + taken.length;
    return put(id, { names: [...n.names ?? [], name], ...n.args && { args: [...n.args, M.make("number", "0")] } });
  }
  if (n.kind === "map") return put(id, { args: [...args, M.make("text", "?".repeat(args.length / 2 + 1)), args.at(-1) ? M.fresh(args.at(-1)) : M.make("number", "0")] });
  let now;
  if (n.kind === "case") now = another(M.place(root(), id).parent);
  else if (n.kind === "list") now = ["number", "text", "bool"].includes(args.at(-1)?.kind) ? { ...M.make(args.at(-1).kind, args.at(-1).kind === "text" ? "" : args.at(-1).text) } : args.length ? M.fresh(args.at(-1)) : M.make("number", "0");
  else if (["print", "write"].includes(n.text)) now = M.make("text", "");
  else {
    const all = M.names(root()), i = args.length - (n.kind === "method" ? 1 : 0), its = all.functions.get(n.text) ?? [...all.things.values()].flatMap(x => x.functions).find(f => f.name === n.text), field = all.things.get(n.text)?.values[i]?.args[0];
    const given = field ?? its?.starts[i - its.params.length + its.starts.length];
    now = given ? M.fresh(given) : M.make("number", "0");
  }
  put(id, { args: [...args, now], ...n.names?.length && n.kind !== "list" && { names: [...n.names, ""] } });
  requestAnimationFrame(() => { const e = elementOf(now.id); if (e?.dataset.act === "type") click(e); });
}
/** One more value for a `match`: two equal ones would be a mistake. */
function another(n) {
  const all = (n.next ?? []).flatMap(x => x.args ?? []).flatMap(a => a.kind === "to" ? a.args : a), texts = all.filter(a => a.kind === "text").map(a => a.text);
  if (!texts.length) return M.make("number", String(Math.floor(Math.max(0, ...all.filter(a => a.kind === "number").map(a => +a.text.replace(/_/g, "")))) + 1));
  let text = "?";
  while (texts.includes(text)) text += "?";
  return M.make("text", text);
}
function addPart(id, kind) {
  const n = nodeOf(id), next = n.next ?? [], part = M.make(kind, undefined, { elif: [M.make("bool", "true")], case: kind === "case" && [another(n)] }[kind]);
  put(id, { next: kind !== "else" && next.at(-1)?.kind === "else" ? [...next.slice(0, -1), part, next.at(-1)] : [...next, part] });
}

// ---- comments and lines written as text

const bare = s => (s ?? "").replace(/^# ?/gm, "");
export function comment(id) {
  const line = M.lineOf(root(), id), e = elementOf(line.id), row = e.querySelector(".row");
  if (line.kind === "note") return click(e.querySelector("[data-act=note]"));
  const said = el("span.said", {});
  row.querySelector(":scope > .said")?.remove();
  row.append(said);
  typeIn(said, bare(line.note), v => put(line.id, { note: v.trim() && "# " + v.trim().replace(/\n/g, " ") }), {});
  typing.addEventListener("blur", () => { app.redraw(line); });
}
async function asText(id) {
  const line = M.lineOf(root(), id), { text } = await app.engine.write([{ ...line, gap: false }]);
  const n = M.make("code", text.trimEnd());
  app.store.commit(M.change(root(), line.id, () => n), { select: n.id });
  click(elementOf(n.id).querySelector(".raw"));
}
function typeCode(e, n) {
  typeIn(e, n.text.trimEnd(), async v => {
    const { tree } = await app.engine.read(v + "\n");
    app.store.commit(M.change(root(), n.id, () => tree ? tree.map(M.number) : { ...n, text: v }));
  }, { lines: true });
}

// ---- a click on something

/** Returns true when it was something to change. */
export function click(target) {
  const e = target.closest("[data-act]");
  if (!e) return false;
  const owner = e.closest("[data-id]"), id = +(e.dataset.for ?? e.dataset.id ?? owner.dataset.id), n = nodeOf(id), index = +(e.dataset.index ?? 0);
  if (!n) return false;
  switch (e.dataset.act) {
    case "type": typeValue(e, n); break;
    case "part": typePart(e, n); break;
    case "bool": swap(id, { ...M.make("bool", n.text === "true" ? "false" : "true"), id }); break;
    case "color": chooseColor(e, n); break;
    case "choose": choose(e, n); break;
    case "sign": chooseSign(e, n); break;
    case "variable": chooseVariable(e, n); break;
    case "field": chooseField(e, n); break;
    case "plus": more(id, e.dataset.what); break;
    case "note": typeIn(e, bare(n.text), v => put(id, { text: v.split("\n").map(l => "# " + l).join("\n") }), { lines: true }); break;
    case "code": typeCode(e, n); break;
    case "said": comment(id); break;
    case "module": n.kind === "use" ? newName(e, t("name"), n.text.replace(/"/g, ""), [], v => put(id, { text: `"${v}"` })) : menu(e, MODULES.map(m => [`${m} (${app.words.modules[m]})`, () => put(id, { text: m }), { on: m === n.text }])); break;
    case "define": n.kind === "has" ? renameIt(e, "field", n.text) : renameIt(e, "function", n.text); break;
    case "named": {
      const now = n.names?.[index] ?? n.text;
      if (n.kind === "global") menu(e, [...M.names(root()).variables.keys()].map(v => [v, () => put(id, { names: n.names.map((x, i) => i === index ? v : x) }), { on: v === now }]));
      else renameIt(e, "variable", now);
      break;
    }
    case "param": menu(e, [[t("renameAll", n.names[index]), () => renameIt(elementOf(id) ?? e, "variable", n.names[index])], [t("dropPart", n.names[index]), () => { const bare = n.names.length - (n.args?.length ?? 0); put(id, { names: n.names.filter((_, i) => i !== index), args: (n.args ?? []).filter((_, i) => i !== index - bare) }); }]]);
  }
  return true;
}

// ---- the menu of a block

const key = k => keyName("Ctrl " + k);
export function blockMenu(id, anchor) {
  const n = nodeOf(id), line = M.lineOf(root(), id), value = M.isValue(root(), id), call = (n.kind === "call" || n.kind === "method") && CALLS.get(keyOf(n)), args = n.args ?? [], act = app.act;
  const from = n.kind === "method" ? 1 : 0, given = new Set(args.map((_, i) => paramAt(n, i)));
  const options = (call?.params ?? []).filter((p, i) => p.start && !given.has(i));
  const parts = n.kind === "if" ? [[t("addElif"), () => addPart(id, "elif"), { icon: "plus" }], n.next?.at(-1)?.kind !== "else" && [t("addElse"), () => addPart(id, "else"), { icon: "plus" }]] : n.kind === "match" ? [[t("addCase"), () => addPart(id, "case"), { icon: "plus" }], n.next?.at(-1)?.kind !== "else" && [t("addElse"), () => addPart(id, "else"), { icon: "plus" }]] : [];
  const only = n.next?.filter(x => x.kind === "case").length === 1; // a match keeps one value
  const drop = (n.next ?? []).filter(x => x.kind !== "catch" && !(only && x.kind === "case")).map(x => [t("dropPart", app.words.blocks[x.kind].replace(/ ?%1 ?/, " … ").trim() + (x.kind === "case" ? " " + x.args.map(a => a.text ?? "…").join(", ") : "")), () => app.store.commit(M.remove(root(), x.id)), { icon: "minus" }]);
  // a value that can be missing: the last ones of a list, of "show", or those with a name
  const last = args.length > from && (["list", "map"].includes(n.kind) || n.kind === "case" && args.length > 1 || ["print", "write"].includes(n.text) || (call ? call.params[paramAt(n, args.length - 1)]?.start : false));
  menu(anchor ?? elementOf(id), [
    ...parts, ...drop,
    ...options.map(p => [t("addOption", app.words.options[p.name] ?? p.name), () => { const names = args.map((_, i) => n.names?.[i] ?? ""); put(id, { args: [...args, start0(p.type, p.start)], names: [...names, p.name] }); }, { icon: "plus" }]),
    last && [t("dropValue"), () => put(id, { args: args.slice(0, n.kind === "map" ? -2 : -1), ...n.names && { names: n.names.slice(0, -1) } }), { icon: "minus" }],
    n.kind === "return" && !args.length && [t("addValue"), () => put(id, { args: [M.make("number", "0")] }), { icon: "plus" }],
    parts.length || drop.length || options.length || last ? null : false,
    [t("duplicate"), () => act.duplicate(id), { icon: "copy", keys: key("D") }],
    [t("copy"), () => act.copy(id), { keys: key("C") }], [t("cut"), () => act.cut(id), { keys: key("X") }], [t("paste"), () => act.paste(id), { keys: key("V"), off: !app.clipboard }],
    [t("comment"), () => comment(id), { icon: "note" }],
    line.kind !== "code" && line.kind !== "note" && [t("toText"), () => asText(id), { icon: "text" }],
    null,
    !value && [t("up"), () => act.move(id, false), { icon: "up" }], !value && [t("down"), () => act.move(id, true), { icon: "down" }],
    [t("remove"), () => app.throwAway([id]), { icon: "bin", keys: keyName(app.words.shortcuts[6][0]) }],
  ]);
}

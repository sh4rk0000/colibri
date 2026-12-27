// The blocks that can be taken: the families, the search, and what the program itself defines.

import { FAMILIES, FIRST_FAMILIES, STARTS } from "./catalog.js";
import { takeFrom } from "./drag.js";
import { single } from "./draw.js";
import { newVariable } from "./edit.js";
import { isValueBlock } from "./actions.js";
import * as M from "./model.js";
import { $, el, icon, phone, t } from "./ui.js";

const LOOPS = { game: ["game.open(\"My game\", 800, 600)\nwhile game.running()\n    game.clear(\"black\")"], ui: ["ui.open(\"My window\", 360, 420)\nwhile ui.running()"] };

/** An example of the catalog as a program that can be read: something inside each block. */
function whole(text) {
  if (text.startsWith("= ")) text = "_ = " + text.slice(2);
  const lines = text.split("\n"), deep = l => l.search(/\S/);
  return lines.flatMap((l, i) => {
    const opens = /^\s*(if|else|while|repeat|for|func|try|catch)\b/.test(l), inside = i + 1 < lines.length && deep(lines[i + 1]) > deep(l);
    return opens && !inside ? [l, " ".repeat(deep(l) + 4) + "pass"] : [l];
  }).join("\n");
}

/** Reads all the examples with the real parser, once, in the words of this language. */
export async function makeKit(engine, words) {
  const texts = [...new Set([...FAMILIES.flatMap(f => [...f[1], ...f[2]]), ...LOOPS.game, ...LOOPS.ui, ...Object.values(STARTS)])];
  const { tree, mistake } = await engine.read(texts.map((x, i) => `\n#@${i}\n\n${whole(x)}\n`).join(""));
  if (!tree) throw new Error(mistake?.message);
  const say = w => words.samples[w] ?? w, made = new Map(), names = Object.keys(STARTS);
  const translate = n => {
    const out = { ...n };
    delete out.src; delete out.col; delete out.gap;
    if (["text", "part", "name", "func", "has", "thing", "catch", "use"].includes(n.kind) || n.kind === "call" && n.text === "greet") out.text = say(n.text);
    if (n.names && !["call", "method", "chain"].includes(n.kind)) out.names = n.names.map(say);
    for (const k of ["args", "body", "next"]) if (n[k]) out[k] = n[k].map(translate);
    return out;
  };
  let now;
  for (const n of tree) {
    if (n.kind === "note" && n.text.startsWith("#@")) made.set(texts[+n.text.slice(2)], now = []);
    else now.push(translate(n.kind === "set" && n.args[0].text === "_" ? n.args[1] : n));
  }
  return {
    lines: text => made.get(text).map(M.fresh),
    starts: new Map(names.map(x => [say(x), M.number(made.get(STARTS[x])[0])])),
  };
}

export class Palette {
  constructor(app) {
    this.app = app;
    this.family = "show";
    this.more = new Set();
    takeFrom($("shelf"), app, target => {
      const box = target.closest(".example");
      return box && { nodes: this.take(box), element: box.firstElementChild, moved: false };
    });
    $("shelf").addEventListener("click", e => {
      const box = e.target.closest(".example");
      if (box && !app.justDragged()) app.add(this.take(box));
    });
    // the families and the blocks are one list for the arrows
    $("tree").addEventListener("keydown", e => {
      const box = e.target.closest(".example"), family = e.target.closest(".family"), list = [...$("tree").querySelectorAll(".family,.example,.make,.quiet")].filter(x => x.offsetParent);
      const at = list.indexOf(e.target), to = { ArrowDown: at + 1, ArrowUp: at - 1 }[e.key];
      if (box && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); app.add(this.take(box)); }
      if (family && (e.key === "ArrowRight" || e.key === "ArrowLeft") && (e.key === "ArrowRight") !== (this.family === family.dataset.family)) family.click();
      if (to === -1) $("search").focus();
      else if (to !== undefined && at >= 0) { e.preventDefault(); list[to]?.focus(); }
      if (e.key === "Escape") $("canvas").focus();
    });
    phone.addEventListener("change", () => this.draw());
    $("search").addEventListener("input", () => this.draw());
    $("search").addEventListener("keydown", e => {
      e.stopPropagation();
      const first = $("shelf").querySelector(".example");
      if (e.key === "ArrowDown") { e.preventDefault(); first?.focus(); }
      if (e.key === "Enter" && first) { e.preventDefault(); app.add(this.take(first)); this.clear(); $("canvas").focus(); }
      if (e.key === "Escape") { this.clear(); $("canvas").focus(); }
    });
  }
  clear() { $("search").value = ""; this.draw(); }
  take(box) { return this.examples[+box.dataset.example].map(M.fresh); }
  /** Opens a family, or closes all of them. */
  show(family) {
    this.family = family;
    $("search").value = "";
    this.draw();
    const box = $("tree"), head = $("families").querySelector("[aria-expanded=true]");
    if (phone.matches) { box.scrollTop = 0; if (head) $("families").scrollLeft = head.offsetLeft - (box.clientWidth - head.offsetWidth) / 2; }
    else if (head && $("shelf").getBoundingClientRect().bottom > box.getBoundingClientRect().bottom) box.scrollTop += head.getBoundingClientRect().top - box.getBoundingClientRect().top;
  }

  /** What the program has: its variables, its functions, its things, ready to be used. */
  own(family) {
    const all = M.names(this.app.store.root), name = v => M.make("name", v), zero = () => M.make("number", "0");
    if (family === "variables") return [...all.variables.keys()].map(v => [name(v)]);
    const call = f => M.make("call", f.name, f.params.slice(0, f.params.length - f.starts.length).map(zero));
    if (family === "functions") return [...all.functions.values()].map(f => [call(f)]);
    if (family !== "things") return [];
    return [...all.things.values()].flatMap(x => {
      const its = [...all.variables].find(([, kind]) => kind === x.name)?.[0] ?? x.name.toLowerCase();
      return [[M.make("set", undefined, [name(its), M.make("call", x.name)])], ...x.values.map(v => [M.make("dot", v.text, [name(its)])]), ...x.functions.map(f => [M.make("method", f.name, [name(its), ...f.params.slice(0, f.params.length - f.starts.length).map(zero)])])];
    });
  }

  /** Draws the families and the blocks of the chosen one, or those that were searched. */
  draw() {
    const { app } = this, { words, kit } = app, wanted = plain($("search").value.trim());
    this.families(words, wanted);
    this.examples = [];
    const root = app.store.root, box = $("shelf"), out = [];
    const add = nodes => {
      nodes = M.suit(root, nodes, kit);
      const value = nodes.length === 1 && isValueBlock(nodes[0], root), e = el("div.example", { tabindex: -1, role: "button", data: { example: this.examples.length } }, el("div", {}, ...nodes.map(n => single({ ...n, value }))));
      e.querySelectorAll("[id]").forEach(x => x.removeAttribute("id"));
      this.examples.push(nodes);
      out.push(e);
    };
    if (wanted) {
      const seen = new Set();
      for (const [f, a, b] of FAMILIES) for (const x of [...this.own(f), ...[...a, ...b].map(kit.lines)]) {
        const before = out.length;
        add(x);
        const e = out.at(-1), says = plain(e.textContent + " " + words.families[f]) + JSON.stringify(x.map(function bare(n) { return [n.text, n.kind, n.args?.map(bare)]; })).toLowerCase();
        if (!wanted.split(/\s+/).every(w => says.includes(w)) || seen.has(e.textContent)) { out.length = before; this.examples.length = before; } else seen.add(e.textContent);
      }
      if (!out.length) out.push(el("p.soft", {}, t("nothing", $("search").value.trim())));
    } else if (this.family) {
      const [f, a, b] = FAMILIES.find(x => x[0] === this.family), own = this.own(f), open = this.more.has(f);
      box.setAttribute("aria-label", words.families[f]);
      if (f === "variables") out.push(el("button.make", { type: "button", onclick: e => newVariable(e.currentTarget) }, icon("plus"), t("newVariable")));
      own.forEach(add);
      if (own.length) out.push(el("hr"));
      a.forEach(x => add(kit.lines(x)));
      if (b.length) out.push(el("button.quiet", { type: "button", "aria-expanded": String(open), onclick: () => { open ? this.more.delete(f) : this.more.add(f); this.draw(); } }, icon(open ? "less" : "more"), t(open ? "less" : "more")));
      if (open) b.forEach(x => add(kit.lines(x)));
    }
    const top = $("tree").scrollTop;
    box.replaceChildren(...out);
    box.hidden = !out.length;
    $("tree").scrollTop = top;
    const first = box.querySelector(".example");
    if (first) first.tabIndex = 0;
  }
  /** One line for each family. The blocks of the open one are under it; on a phone, under all of them. */
  families(words, wanted) {
    const box = $("families"), shelf = $("shelf");
    if (this.spoken !== words) {
      this.spoken = words;
      $("tree").append(shelf);
      box.replaceChildren(...FAMILIES.map(([f], i) => el(`button.family.f-${f}${i === FIRST_FAMILIES ? ".rest" : ""}`, { type: "button", data: { family: f }, onclick: () => this.show(f === this.family && !phone.matches ? "" : f) }, icon(f), el("span", {}, words.families[f]), icon("chevron"))));
    }
    box.hidden = !!wanted;
    let open = null;
    for (const b of box.querySelectorAll(".family")) {
      const on = b.dataset.family === this.family;
      if (on) open = b;
      b.setAttribute("aria-expanded", String(on));
      b.tabIndex = on || !this.family && b === box.firstElementChild ? 0 : -1;
    }
    if (wanted || phone.matches || !open) { if (shelf.parentElement !== $("tree")) $("tree").append(shelf); }
    else if (open.nextElementSibling !== shelf) open.after(shelf);
  }
}
/** Without accents and capitals: "repeter" finds "répéter". */
const plain = s => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

// Puts the page together. The tree of blocks is in `store`; everything else is drawn from it.

import { addLines, addValue, asLine, belongs, isValueBlock, step } from "./actions.js";
import { takeFrom, dragging } from "./drag.js";
import * as draw from "./draw.js";
import * as edit from "./edit.js";
import { onComputer, start as startEngine } from "./engine.js";
import * as keys from "./keys.js";
import * as M from "./model.js";
import { Palette, makeKit } from "./palette.js";
import { Projects } from "./projects.js";
import { Result } from "./run.js";
import { Text } from "./text.js";
import * as tour from "./tour.js";
import { $, close, el, grip, icon, keep, kept, keyName, menu, phone, sound, soundsOn, speak, t, toast } from "./ui.js";

const LANGUAGES = ["en", "fr"]; // each one has its file in words/ and its ready projects in start/
const body = document.body;

class App {
  files = [];
  clipboard = null;
  size = +(kept("blockibri zoom") ?? 0);

  async start() {
    this.setLook(kept("blockibri look"));
    this.store = new M.Store(() => this.show());
    await this.setLanguage(wantedLanguage());
    try { this.engine = await startEngine(); } catch { return toast(t("noBrowser")); }
    this.engine.speak(this.language);
    this.kit = await makeKit(this.engine, this.words);
    edit.start(this);
    this.text = new Text(text => this.fromText(text));
    this.result = new Result(this);
    this.palette = new Palette(this);
    this.projects = new Projects(this);
    this.listen();
    keys.listen(this);
    this.zoom();
    const first = await this.projects.start();
    body.classList.remove("starting");
    if (first) tour.start(this);
  }

  // ---- from the tree to the page

  show() {
    const { store } = this;
    draw.draw(store.root, $("program"));
    $("program").classList.toggle("empty", !store.root.body.length);
    $("undo").disabled = !store.past.length;
    $("redo").disabled = !store.future.length;
    this.mark();
    const now = M.names(store.root), names = JSON.stringify([[...now.variables], [...now.functions.keys()], [...now.things.values()].map(x => [x.name, x.values.length, x.functions.length])]);
    if (names !== this.names) { this.names = names; this.palette.draw(); }
    if (!this.quiet) this.write();
  }
  /** Writes the program as text, and keeps it. The last change wins. */
  async write() {
    const turn = this.turn = (this.turn ?? 0) + 1, root = this.store.root, out = await this.engine.write(root.body);
    if (turn !== this.turn || out.text === undefined) return;
    this.text.put(out.text, out.lines);
    this.text.mistake(null);
    body.classList.remove("waits");
    this.text.point(M.lineOf(root, this.store.selected)?.id);
    this.projects.save(out.text);
  }
  /** Somebody changed the text: the blocks follow when it is right. */
  async fromText(text) {
    const turn = this.turn = (this.turn ?? 0) + 1, { tree, mistake } = await this.engine.read(text);
    if (turn !== this.turn) return;
    this.projects.save(text);
    body.classList.toggle("waits", !!mistake);
    this.text.mistake(mistake);
    if (!tree) return;
    this.result.forget();
    this.quiet = true; // the text stays as it was typed until a block changes
    this.store.commit(M.adopt(M.program(tree), this.store.root), { reason: "text" });
    this.quiet = false;
    this.text.lines = new Map((await this.engine.write(this.store.root.body)).lines);
  }
  /** Another program. One with a mistake is a single block of text, so that nothing is lost. */
  async load(text) {
    this.stop();
    this.result?.clear();
    const { tree } = text.trim() ? await this.engine.read(text) : { tree: [] };
    this.names = "";
    this.store.open(M.program(tree ? tree.map(M.number) : [M.make("code", text.trimEnd())]));
    $("canvas").scrollTo(0, 0);
    this.sheet(false);
  }
  redraw() { draw.speak(this.words); draw.draw(this.store.root, $("program")); this.mark(); }

  // ---- the selected block

  mark() {
    document.querySelectorAll("#program .selected").forEach(e => e.classList.remove("selected"));
    const id = this.store.selected, e = id && document.getElementById("b" + id);
    if (e) e.classList.add("selected");
    $("canvas").setAttribute("aria-activedescendant", e ? e.id : "");
  }
  select(id, show = false) {
    this.store.selected = id;
    this.store.reason = "";
    this.mark();
    const line = M.lineOf(this.store.root, id);
    this.text.point(line?.id);
    if (show && id) this.reveal(document.getElementById("b" + id));
  }
  reveal(e) {
    const c = $("canvas").getBoundingClientRect(), row = (e.querySelector?.(".row") ?? e).getBoundingClientRect();
    if (row.top < c.top + 20 || row.bottom > c.bottom - 60) $("canvas").scrollBy({ top: row.top - c.top - c.height / 3, behavior: "smooth" });
    if (row.left < c.left || row.left > c.right - 60) $("canvas").scrollBy({ left: row.left - c.left - 40, behavior: "smooth" });
  }
  say(text) { $("says").textContent = text; }

  // ---- what can be done

  /** A block chosen without dragging it: after the selected one, or in its place for a value. */
  add(nodes) {
    const { store, kit } = this, root = store.root, first = nodes[0], value = nodes.length === 1 && isValueBlock(first, root), p = store.selected && M.place(root, store.selected);
    let now;
    const place = value && p && (p.key === "args" ? p.node : null), type = place && document.getElementById("b" + place.id)?.dataset.takes;
    if (place && type && draw.fits(first, type)) now = addValue(root, first, place.id, { wrap: true }, kit);
    else {
      const lines = value ? [asLine(first)] : nodes, where = this.whereFor(lines);
      now = addLines(root, lines, where, kit);
    }
    store.commit(now, { select: first.id });
    this.say(t("added"));
    sound(520);
    const e = document.getElementById("b" + first.id);
    if (e) { this.reveal(e); e.animate([{ transform: "scale(.94)", opacity: .4 }, { transform: "none", opacity: 1 }], { duration: 160, easing: "ease-out" }); }
    tour.tell("dropped");
  }
  whereFor(lines) {
    const root = this.store.root, now = M.lineOf(root, this.store.selected), fine = owner => lines.every(n => belongs(n, owner));
    if (now) {
      if (draw.holds(now) && !now.body && fine(now)) return { of: now.id };
      for (let p = M.place(root, now.id); p?.parent; p = M.place(root, p.parent.id)) {
        if (p.key === "body" && fine(p.parent)) return { of: p.parent.id, before: p.parent.body[p.index + 1]?.id };
      }
    }
    // a drawing goes in the loop of the window
    let loop = 0;
    if (lines.every(n => n.kind === "method")) M.each(root, n => { if (n.kind === "while" && n.args[0].kind === "method" && n.args[0].text === "running" && n.args[0].args[0].text === lines[0].args[0].text) loop = n.id; });
    return { of: loop };
  }
  throwAway(ids) {
    let root = this.store.root;
    const p = M.place(root, ids[0]), near = p && p.key !== "args" ? p.parent[p.key][p.index + ids.length] ?? p.parent[p.key][p.index - 1] ?? p.parent : null;
    for (const id of ids) {
      const parent = M.place(root, id)?.parent;
      root = M.remove(root, id);
      if (parent?.kind === "join") root = M.change(root, parent.id, n => ({ ...M.simple(n), id: n.id }));
    }
    if (root === this.store.root) return;
    const before = this.store.root;
    this.store.commit(root, { select: near?.id ?? 0 });
    sound(200, .09);
    toast(t("thrown"), t("bring"), () => { if (this.store.root === root) this.store.undo(); else this.store.commit(before); });
  }
  act = {
    duplicate: id => {
      const { store } = this, line = M.lineOf(store.root, id);
      if (!line) return;
      const p = M.place(store.root, line.id), copy = M.fresh(line);
      if (["func", "thing"].includes(copy.kind)) copy.text = free(copy.text, M.names(store.root));
      store.commit(M.insert(store.root, p.parent.id, p.key, p.index + 1, [copy]), { select: copy.id });
    },
    copy: id => { const n = M.place(this.store.root, id)?.node; if (n?.id) { this.clipboard = n; toast(t("copy") + " ✓"); } },
    cut: id => { this.act.copy(id); if (id) this.throwAway([id]); },
    paste: id => { if (this.clipboard) { if (id) this.store.selected = id; this.add([M.fresh(this.clipboard)]); } },
    move: (id, down) => this.store.commit(step(this.store.root, id, down)),
  };

  // ---- running

  /** Runs the program, again if it was running. */
  async run(slowly) {
    edit.stopTyping();
    this.text.send();
    if (phone.matches) this.view("result");
    await this.stop();
    setTimeout(() => this.result.start(this.text.value, this.projects.file, slowly), 30); // after the last change
    tour.tell("ran");
  }
  stop() { return this.result?.stop(); }
  running(on) {
    body.classList.toggle("running", on);
    if (!on && document.activeElement === $("halt")) $("run").focus();
    $("halt").disabled = !on;
    $("slow").setAttribute("aria-pressed", String(on && this.result.going === this.result.steps));
    $("go").replaceChildren(icon(on ? "stop" : "run"), el("span", {}, t(on ? "stop" : "run")));
  }
  async build() {
    if (!await this.projects.saveFile()) return;
    this.stop();
    const { result } = this;
    result.clear();
    result.say("note", t("building") + "\n");
    result.state(t("running"));
    this.view("result");
    result.going = this.engine.build(this.projects.file, {
      out: x => result.say("", x), bad: x => result.say("bad", x), lost: () => { result.end(); result.say("bad", t("lost") + "\n"); },
      end: code => { result.end(); if (!code) result.say("note", t("built", this.projects.folder) + "\n"); result.state(t(code ? "failed" : "done"), code ? "bad" : "good"); },
    });
    this.running(true);
  }
  save() { onComputer ? this.projects.saveFile() : toast(t("saved", this.projects.now.name)); }

  // ---- the page

  /** On a small screen, one thing at a time: the blocks, the text or the result. */
  view(name) {
    const now = body.dataset.view === name ? "" : name;
    body.dataset.view = name === "result" ? "result" : now;
    body.classList.remove("sheet");
    if (name === "text") this.dock("text");
    this.tabs();
  }
  /** Under the result: the text of the program, or the messages. */
  dock(name) {
    for (const x of ["text", "messages"]) {
      const tab = $("tab-" + x);
      $(x).hidden = x !== name;
      tab.setAttribute("aria-selected", String(x === name));
      tab.tabIndex = x === name ? 0 : -1;
    }
    if (name === "messages") $("tab-messages").lastElementChild.hidden = true;
  }
  /** The sizes of the panels: this browser remembers them. */
  panels() {
    let sizes = {};
    try { sizes = JSON.parse(kept("blockibri panels")) ?? {}; } catch {}
    const main = document.querySelector("main"), look = (name, v) => v ? main.style.setProperty("--" + name, v) : main.style.removeProperty("--" + name);
    for (const [name, v] of Object.entries(sizes)) look(name, v);
    const put = (name, write) => v => {
      sizes[name] = v === null ? undefined : write(v);
      look(name, sizes[name]);
      keep("blockibri panels", JSON.stringify(sizes));
      dispatchEvent(new Event("resize")); // for the window of a program
    };
    const wide = v => Math.round(v) + "px", side = $("side");
    // the program always keeps some room: style.css has the same limits
    grip($("grip-palette"), { size: () => $("palette").offsetWidth, limits: () => [220, innerWidth * .34], put: put("palette", wide) });
    grip($("grip-side"), { sign: -1, size: () => side.offsetWidth, limits: () => [280, innerWidth * .5], put: put("side", wide) });
    grip($("grip-result"), { upright: false, size: () => $("result").offsetHeight, limits: () => [120, side.offsetHeight - 120], put: put("result", v => (v / side.offsetHeight * 100).toFixed(1) + "%") });
  }
  sheet(on = !body.classList.contains("sheet")) {
    body.dataset.view = "";
    body.classList.toggle("sheet", on);
    this.tabs();
  }
  tabs() {
    $("open").setAttribute("aria-pressed", String(body.classList.contains("sheet")));
    $("showtext").setAttribute("aria-pressed", String(body.dataset.view === "text"));
    $("showresult").setAttribute("aria-pressed", String(body.dataset.view === "result"));
  }
  search() { if (phone.matches) this.sheet(true); $("search").focus(); $("search").select(); }
  zoom(by) {
    this.size = by === 0 ? 0 : Math.max(-4, Math.min(6, this.size + (by ?? 0)));
    keep("blockibri zoom", this.size);
    $("sheet").style.fontSize = (matchMedia("(pointer:coarse)").matches ? 15 : 14) * 1.12 ** this.size + "px";
    $("percent").textContent = (1.12 ** this.size).toLocaleString(this.language, { style: "percent" });
  }
  async setLanguage(name) {
    this.words = (await import(`../words/${name}.js`)).default;
    this.language = document.documentElement.lang = $("language").value = name;
    speak(this.words);
    draw.speak(this.words);
    for (const e of document.querySelectorAll("[data-t]")) for (const pair of e.dataset.t.split(" ")) {
      const [what, key] = pair.split(":");
      what === "text" ? e.textContent = t(key) : e.setAttribute(what, keyName(t(key)));
    }
  }
  async changeLanguage(name) {
    choice.set(name);
    await this.setLanguage(name);
    this.engine.speak(name);
    this.kit = await makeKit(this.engine, this.words);
    this.palette.draw();
    this.redraw();
    this.zoom();
    this.projects.look();
    this.running(!!this.result.going);
    if (!this.result.going) this.result.clear();
    if (tour.step() >= 0) tour.start(this);
  }
  setLook(name) {
    document.documentElement.dataset.look = name = name === "light" ? "light" : "dark";
    keep("blockibri look", name);
    document.querySelector("[name=theme-color]").content = name === "light" ? "#e6e6e6" : "#242424";
  }
  dropped(moved) {
    this.lastDrop = performance.now();
    if (!moved) { this.sheet(false); tour.tell("dropped"); }
  }
  /** What a click is for: all the height of a block belongs to the values that are in it. */
  aimed({ target, clientX: x, clientY: y }) {
    if (target.closest("[data-act]")) return target;
    const near = [...target.closest(".bar")?.querySelectorAll("[data-act]") ?? []].map(e => [e, e.getBoundingClientRect()]).filter(([, r]) => x > r.left - 3 && x < r.right + 3);
    const far = r => Math.max(r.top - y, y - r.bottom);
    return near.filter(([, r]) => far(r) < 16).sort((a, b) => far(a[1]) - far(b[1]))[0]?.[0] ?? target;
  }
  justDragged() { return performance.now() - (this.lastDrop ?? -1e9) < 80; }
  typed() { tour.tell("typed"); }
  /** Tab while typing: the next place of the same line. */
  nextPlace(back) {
    setTimeout(() => {
      const line = document.getElementById("b" + M.lineOf(this.store.root, this.store.selected)?.id), list = [...line?.querySelector(".row")?.querySelectorAll("[data-act=type],[data-act=part]") ?? []];
      const at = list.findIndex(e => +e.dataset.id === this.store.selected || +e.closest("[data-id]").dataset.id === this.store.selected), next = list[at + (back ? -1 : 1)];
      if (next) { this.select(+next.closest("[data-id]").dataset.id); edit.click(next); } else $("canvas").focus({ preventScroll: true });
    });
  }

  listen() {
    const canvas = $("canvas"), { store } = this;
    /** What the mouse takes: the value under it, or the line. With Shift, also the lines below. */
    takeFrom(canvas, this, (target, e) => {
      const root = store.root, chip = target.closest("[data-act=named],[data-act=param]");
      if (chip) {
        const n = M.place(root, +chip.closest("[data-id]").dataset.id).node;
        if (n.kind !== "global" && (n.names?.length || n.text)) return { nodes: [M.make("name", n.names?.[+chip.dataset.index] ?? n.text)], element: chip, moved: false };
      }
      let block = target.closest(".value,.join,.line");
      if (!block || target.closest(".bubble")) return null;
      if (block.dataset.takes === "target") block = block.closest(".line");
      const id = +block.dataset.id, p = M.place(root, id);
      if (!p) return null;
      let nodes = [p.node];
      if (e.shiftKey && p.key === "body") nodes = p.parent.body.slice(p.index).filter(n => ["func", "thing"].includes(n.kind) === ["func", "thing"].includes(p.node.kind));
      return { nodes, element: block, moved: true };
    });
    canvas.addEventListener("click", e => {
      if (this.justDragged() || e.target.closest("input,textarea,.bubble")) return;
      const block = e.target.closest("[data-id]");
      if (!block) { this.select(0); return; }
      this.select(+block.dataset.id);
      canvas.focus({ preventScroll: true });
      if (!edit.click(this.aimed(e))) this.tools(block);
    });
    canvas.addEventListener("contextmenu", e => {
      const block = e.target.closest("[data-id]");
      if (!block || e.target.closest("input,textarea")) return;
      e.preventDefault();
      if (dragging()) return;
      this.select(+block.dataset.id);
      edit.blockMenu(+block.dataset.id, { getBoundingClientRect: () => new DOMRect(e.clientX, e.clientY - 8, 0, 8) });
    });
    canvas.addEventListener("scroll", () => { if (!edit.isTyping()) close(); this.tools(null); }, { passive: true });
    canvas.addEventListener("wheel", e => { if (e.ctrlKey || e.metaKey) { e.preventDefault(); const now = performance.now(); if (now - (this.wheeled ?? 0) > 60) { this.wheeled = now; this.zoom(e.deltaY < 0 ? 1 : -1); } } }, { passive: false });
    // a block and its line of text show each other
    canvas.addEventListener("pointerover", e => { const id = +(e.target.closest(".line,.row[data-id]")?.dataset.id ?? 0); if (!dragging()) this.text.point(id || M.lineOf(store.root, store.selected)?.id); });
    canvas.addEventListener("pointerleave", () => this.text.point(M.lineOf(store.root, store.selected)?.id));
    $("code").addEventListener("click", () => { const line = $("code").value.slice(0, $("code").selectionStart).split("\n").length; this.select(this.text.blockAt(line), true); });

    const on = (id, f) => { $(id).onclick = f; };
    on("undo", () => store.undo());
    on("redo", () => store.redo());
    on("run", () => this.run());
    on("go", () => this.result.going ? this.stop() : this.run());
    for (const x of ["text", "messages"]) {
      on("tab-" + x, () => this.dock(x));
      $("tab-" + x).onkeydown = e => { if (e.key === "ArrowLeft" || e.key === "ArrowRight") { const to = x === "text" ? "messages" : "text"; this.dock(to); $("tab-" + to).focus(); } };
    }
    on("halt", () => this.stop());
    on("slow", () => this.run(true));
    on("open", () => this.sheet());
    on("showtext", () => this.view("text"));
    on("showresult", () => body.dataset.view === "result" ? (body.dataset.view = "", this.tabs()) : this.view("result"));
    on("examples", () => this.projects.gallery());
    on("bigger", () => this.zoom(1));
    on("smaller", () => this.zoom(-1));
    on("percent", () => this.zoom(0));
    on("more", () => this.options());
    $("language").onchange = e => this.changeLanguage(e.target.value);
    addEventListener("beforeunload", () => { edit.stopTyping(); this.text.send(); });
    this.running(false);
    this.dock("text");
    this.panels();
  }
  options() {
    const dark = document.documentElement.dataset.look !== "light";
    menu($("more"), [
      [t("help"), () => tour.start(this), { icon: "help" }],
      [t("look"), () => this.setLook(dark ? "light" : "dark"), { icon: "look" }],
      [t("sounds"), () => { keep("blockibri sounds", soundsOn() ? "off" : "on"); sound(520); }, { icon: "sounds", on: soundsOn() }],
      [t("keyboard"), () => this.shortcuts(), { icon: "keyboard" }],
      // on a small screen the languages are only here
      ...$("language").offsetParent ? [] : [null, ...[...$("language").options].map(o => [o.text, () => this.changeLanguage(o.value), { on: o.selected }])],
      ...onComputer ? [] : [null, ...[["tryText", "../"], ["games", "../games.html"], ["packages", "../packages/"]].map(([k, to]) => [t(k), () => { location.href = to; }, { icon: "link" }])],
    ]);
  }
  shortcuts() {
    const box = $("gallery"), shut = () => box.close();
    box.className = "small";
    box.replaceChildren(el("header", {}, el("h2", {}, t("keyboard")), el("button.round", { type: "button", "aria-label": t("close"), onclick: shut }, icon("close"))),
      el("dl.shortcuts", {}, ...this.words.shortcuts.flatMap(([k, what]) => [el("dt", {}, el("kbd", {}, keyName(k))), el("dd", {}, what)])));
    box.showModal();
    box.onclick = e => { if (e.target === box) shut(); };
  }
  /** Small buttons over the selected block: a finger has no right button. */
  tools(block) {
    const box = $("tools");
    box.hidden = !block;
    if (!block) return;
    const id = +block.dataset.id, button = (name, key, f) => el("button", { type: "button", title: t(key), "aria-label": t(key), onclick: () => { box.hidden = true; f(); } }, icon(name));
    box.replaceChildren(button("copy", "duplicate", () => this.act.duplicate(id)), button("note", "comment", () => edit.comment(id)), button("bin", "remove", () => this.throwAway([id])), button("dots", "menu", () => edit.blockMenu(id)));
    const r = (block.querySelector(":scope > .row > .bar") ?? block).getBoundingClientRect(), c = $("canvas").getBoundingClientRect(), w = box.offsetWidth;
    const right = r.right + 10 + w < c.right;
    box.style.left = (right ? r.right + 10 : Math.max(c.left + 8, Math.min(r.right - w, c.right - w - 8))) + "px";
    box.style.top = (right ? r.top + (Math.min(r.height, 44) - box.offsetHeight) / 2 : r.top - box.offsetHeight - 6 < c.top ? r.bottom + 6 : r.top - box.offsetHeight - 6) + "px";
  }
}
addEventListener("pointerdown", e => { if (!e.target.closest("#tools")) $("tools").hidden = true; }, true);

/** greet -> greet2 */
function free(name, all) {
  const base = name.replace(/\d+$/, "");
  for (let i = 2; ; i++) if (!all.functions.has(base + i) && !all.things.has(base + i)) return base + i;
}
/** English, or what the person chose: in the menu, or with COLIBRI_LANG on the computer. Never the
 *  language of the browser. On the web, the browser keeps the choice for all our pages; on the computer,
 *  only as long as COLIBRI_LANG stays the same. */
const ASKED = document.documentElement.dataset.language ?? "en";
const choice = {
  get: () => onComputer ? (kept("blockibri language") ?? "").match(`^(\\w+) after ${ASKED}$`)?.[1] : kept("language"),
  set: name => onComputer ? keep("blockibri language", `${name} after ${ASKED}`) : keep("language", name),
};
const wantedLanguage = () => [choice.get(), ASKED].find(l => LANGUAGES.includes(l)) ?? "en";

const app = new App();
app.start();

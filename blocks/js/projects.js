// The projects: kept in the browser on the web, or files of a folder with `coli blocks` (then the
// browser only keeps what is not saved yet). A project is only its text: the blocks come from it.

import { onComputer } from "./engine.js";
import { $, askName, el, icon, keep, kept, keyName, menu, t, toast } from "./ui.js";
import * as tour from "./tour.js";

export const STARTS = ["hello", "guess", "flower", "fruits", "race", "quiz", "calculator", "music"];
/** The small pictures of the ready projects: shapes in a square of 48. */
const ART = {
  hello: ["#00805f", '<path d="M8 12h32v20H22l-8 7v-7H8z" fill="#fff"/><path d="M15 19h18M15 25h11" stroke="#00805f" stroke-width="3"/>'],
  guess: ["#7a4be0", '<rect x="9" y="9" width="30" height="30" rx="7" fill="#fff"/><path d="M19 19a5 5 0 1 1 7 5c-2 1-2 2-2 4" stroke="#7a4be0" stroke-width="3.5" fill="none"/><circle cx="24" cy="33" r="2.2" fill="#7a4be0"/>'],
  flower: ["#1f3f5b", '<g fill="#ff6bb5"><circle cx="24" cy="13" r="7"/><circle cx="34" cy="20" r="7"/><circle cx="30" cy="32" r="7"/><circle cx="18" cy="32" r="7"/><circle cx="14" cy="20" r="7"/></g><circle cx="24" cy="24" r="6" fill="#ffd93d"/>'],
  fruits: ["#2b7a1f", '<circle cx="15" cy="14" r="5" fill="#ff4d4d"/><circle cx="32" cy="21" r="5" fill="#ff9f43"/><path d="M10 33h28l-4 8H14z" fill="#fff"/>'],
  race: ["#4a5560", '<path d="M24 4v8M24 20v8M24 36v8" stroke="#fff" stroke-width="2.5"/><rect x="29" y="24" width="10" height="16" rx="3" fill="#ff4d4d"/><rect x="9" y="7" width="10" height="16" rx="3" fill="#22d3ee"/>'],
  quiz: ["#c2255c", '<rect x="8" y="10" width="32" height="7" rx="3.5" fill="#fff"/><rect x="8" y="21" width="32" height="7" rx="3.5" fill="#ffd93d"/><rect x="8" y="32" width="32" height="7" rx="3.5" fill="#fff"/>'],
  calculator: ["#4353c9", '<rect x="10" y="7" width="28" height="9" rx="3" fill="#fff"/><g fill="#fff"><circle cx="14" cy="23" r="3.4"/><circle cx="24" cy="23" r="3.4"/><circle cx="14" cy="34" r="3.4"/><circle cx="24" cy="34" r="3.4"/></g><rect x="30.600" y="19.600" width="6.800" height="17.800" rx="3.400" fill="#ffd93d"/>'],
  music: ["#a82f86", '<path d="M18 34V13l18-4v21" stroke="#fff" stroke-width="3" fill="none"/><ellipse cx="14" cy="34" rx="5.500" ry="4.200" fill="#fff"/><ellipse cx="32" cy="30" rx="5.500" ry="4.200" fill="#fff"/>'],
};
function art(id) {
  const box = el("span.art", { "aria-hidden": "true" });
  box.innerHTML = `<svg viewBox="0 0 48 48"><rect width="48" height="48" rx="11" fill="${ART[id][0]}"/>${ART[id][1]}</svg>`;
  return box;
}

// ---- a program in an address

const B64 = { "+": "-", "/": "_", "=": "" }, squeeze = async (stream, bytes) => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
async function pack(value) {
  const bytes = await squeeze(new CompressionStream("deflate-raw"), new TextEncoder().encode(JSON.stringify(value)));
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/[+/=]/g, c => B64[c]);
}
async function unpack(s) {
  if (s.length > 200000) throw new Error("too big");
  const bytes = Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), c => c.charCodeAt(0));
  return JSON.parse(new TextDecoder().decode(await squeeze(new DecompressionStream("deflate-raw"), bytes)));
}

const LIST = "blockibri projects", TEXT = "blockibri project ";

export class Projects {
  constructor(app) {
    this.app = app;
    this.now = { id: "", name: "" };
    this.stamp = "";
    $("name").onclick = () => this.menu();
    $("file").onchange = async e => {
      const f = e.target.files[0];
      e.target.value = "";
      if (f) this.add(f.name.replace(/\.coli(\.txt)?$/, ""), await f.text());
    };
  }
  list() { try { return JSON.parse(kept(LIST)) ?? []; } catch { return []; } }
  write(list) { keep(LIST, JSON.stringify(list)); }
  get file() { return this.now.name + ".coli"; }

  /** The first program of the page. Returns true the very first time somebody comes. */
  async start() {
    const shared = location.hash.match(/^#p=([\w-]+)$/);
    if (onComputer) {
      const about = await this.app.engine.files();
      this.place = about.place;
      this.folder = about.folder;
      this.app.files = about.others;
      const name = about.first || kept("blockibri last " + about.place) || about.programs[0] || "";
      if (name) { await this.openFile(name); return false; }
      await this.show(t("untitled").replace(/ /g, "_"), "");
      return !kept("blockibri tour");
    }
    addEventListener("hashchange", () => { if (location.hash.startsWith("#p=")) location.reload(); }); // a link opened over this page
    if (shared) {
      history.replaceState(null, "", location.pathname);
      try {
        const [name, text] = await unpack(shared[1]);
        await this.add(String(name).slice(0, 60), String(text));
        return false;
      } catch {}
    }
    const list = this.list(), last = list.find(p => p.id === kept("blockibri last")) ?? list[0];
    if (last) await this.open(last);
    else await this.add(t("untitled"), "");
    return !kept("blockibri tour");
  }

  /** Called after each change: nothing is lost when the page is closed. */
  save(text) {
    if (onComputer) {
      this.dirty = text !== this.saved;
      keep(`blockibri draft ${this.place} ${this.file}`, this.dirty ? JSON.stringify([text, this.stamp]) : undefined);
    } else {
      keep(TEXT + this.now.id, text);
    }
    this.look();
  }
  look() {
    $("title").textContent = this.now.name;
    document.title = `${this.now.name} · Blockibri`;
    $("dirty").hidden = !(onComputer && this.dirty);
    $("dirty").title = t("unsaved");
  }
  async show(name, text, id = "") {
    tour.stop(); // its steps were about the other program
    this.now = { id, name };
    this.saved ??= "";
    await this.app.load(text);
    this.look();
  }

  // ---- in the browser

  async add(name, text) {
    if (onComputer) {
      this.saved = null; this.stamp = "";
      this.dirty = true;
      return this.show(name.replace(/[^\p{L}\p{N}_-]+/gu, "_") || "program", text);
    }
    const id = Date.now().toString(36) + Math.random().toString(36).slice(2, 6), list = this.list(), used = new Set(list.map(p => p.name));
    let free = name;
    for (let i = 2; used.has(free); i++) free = `${name} ${i}`;
    this.write([{ id, name: free }, ...list]);
    keep(TEXT + id, text);
    return this.open({ id, name: free });
  }
  open({ id, name }) {
    keep("blockibri last", id);
    return this.show(name, kept(TEXT + id) ?? "", id);
  }
  rename(name) {
    if (onComputer) { keep(`blockibri draft ${this.place} ${this.file}`); this.now.name = name.replace(/ /g, "_"); this.stamp = ""; this.saved = null; this.save(this.app.text.value); return; }
    this.now.name = name;
    this.write(this.list().map(p => p.id === this.now.id ? { ...p, name } : p));
    this.look();
  }
  async remove(p) {
    const list = this.list().filter(x => x.id !== p.id);
    this.write(list);
    keep(TEXT + p.id);
    if (p.id === this.now.id) list[0] ? await this.open(list[0]) : await this.add(t("untitled"), "");
  }

  // ---- in a folder of the computer

  async openFile(name) {
    const file = await this.app.engine.open(name), draft = kept(`blockibri draft ${this.place} ${name}`);
    keep("blockibri last " + this.place, name);
    this.saved = file.text ?? null;
    this.stamp = file.stamp ?? "";
    let text = file.text ?? "";
    if (draft) try { [text, this.stamp] = JSON.parse(draft); } catch {}
    this.dirty = text !== this.saved;
    await this.show(name.replace(/\.coli$/, ""), text);
  }
  async saveFile(force = false) {
    const text = this.app.text.value, r = await this.app.engine.save(this.file, text, force ? "any" : this.stamp);
    if (r.changed) {
      menu($("name"), [[t("changed", this.file), () => {}, { off: true }], null, [t("keepMine"), () => this.saveFile(true)], [t("takeOther"), () => { keep(`blockibri draft ${this.place} ${this.file}`); this.openFile(this.file); }]]);
      return false;
    }
    if (r.error || r.lost) { toast(r.error || t("lost")); return false; }
    this.stamp = r.stamp;
    this.saved = text;
    keep("blockibri last " + this.place, this.file);
    this.save(text);
    toast(t("saved", this.file));
    return true;
  }

  // ---- what can be done with a project

  menu() {
    const anchor = $("name"), after = f => () => setTimeout(f);
    menu(anchor, [
      [t("newProject"), () => this.gallery(), { icon: "plus" }],
      onComputer && [t("files", this.folder), after(() => this.pickFile(anchor)), { icon: "files" }],
      null,
      [t("rename"), after(() => askName(anchor, t("name"), this.now.name, v => !v || /[/\\:*?"<>|]/.test(v) ? t("badName") : "", v => this.rename(v)))],
      onComputer && [t("save"), () => this.saveFile(), { icon: "save", keys: keyName("Ctrl S") }],
      onComputer && [t("build"), () => this.app.build(), { icon: "ui" }],
      [t("share"), () => this.share(), { icon: "link" }],
      !onComputer && [t("download"), () => this.download(), { icon: "save" }],
      [t("openFile"), () => $("file").click(), { icon: "files" }],
    ]);
  }
  async pickFile(anchor) {
    const { programs } = await this.app.engine.files();
    menu(anchor, (programs ?? []).map(p => [p, () => this.openFile(p), { on: p === this.file }]));
  }
  download() {
    const a = el("a", { href: URL.createObjectURL(new Blob([this.app.text.value], { type: "text/plain" })), download: this.now.name.replace(/[^\p{L}\p{N}_ -]+/gu, "_") + ".coli" });
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }
  async share() {
    const code = await pack([this.now.name, this.app.text.value]);
    if (code.length > 6000) return toast(t("tooBig"));
    const address = (onComputer ? "https://sh4rk0000.github.io/colibri/blocks/" : location.origin + location.pathname) + "#p=" + code;
    try { await navigator.clipboard.writeText(address); toast(t("shared")); }
    catch { askName($("name"), t("share"), address, () => "", () => {}); }
  }

  /** The ready projects, and those of this browser. */
  gallery() {
    const box = $("gallery"), { words } = this.app, shut = () => box.close();
    const list = onComputer ? [] : this.list();
    const mine = () => list.map(p => el("li" + (p.id === this.now.id ? ".on" : ""), {},
      el("button.open", { type: "button", onclick: () => { shut(); this.open(p); } }, p.name),
      el("button.round", { type: "button", "aria-label": t("removeProject"), title: t("removeProject"), onclick: e => menu(e.currentTarget, [[t("removeSure", p.name), async () => { await this.remove(p); this.gallery(); }, { icon: "bin" }], [t("cancel"), () => {}]]) }, icon("bin"))));
    box.replaceChildren(
      el("header", {}, el("h2", {}, t("examples")), el("button.round", { type: "button", "aria-label": t("close"), onclick: shut }, icon("close"))),
      el("div.cards", {}, el("button.card", { type: "button", onclick: () => { shut(); this.add(t("untitled"), ""); } }, el("span.art.blank", {}, icon("plus")), el("b", {}, t("empties"))),
        ...STARTS.map(id => el("button.card", { type: "button", onclick: async () => { shut(); this.add(words.start[id][0], await (await fetch(`start/${this.app.language}/${id}.coli`)).text()); } }, art(id), el("b", {}, words.start[id][0]), el("small", {}, words.start[id][1])))),
      ...list.length ? [el("h2", {}, t("projects")), el("ul.mine", {}, ...mine())] : []);
    if (!box.open) box.showModal();
    box.onclick = e => { if (e.target === box) shut(); };
  }
}

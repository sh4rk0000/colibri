// The projects: kept in the browser on the web, or files of a folder with `coli blocks` (then the
// browser only keeps what is not saved yet). A project is only its text: the blocks come from it.

import { onComputer } from "./engine.js";
import { $, askName, el, icon, keep, kept, keyName, menu, t, toast } from "./ui.js";
import { paint } from "./text.js";
import * as tour from "./tour.js";

export const STARTS = ["hello", "guess", "flower", "fruits", "race", "quiz", "calculator", "music"];
/** What each one shows, from assets/ideas.py: [width, height, drawing], or what it says, with the answers
 *  between \x01 and \x02. */
const PICTURES = {
  hello: { en: "What is your name? \x01Zoe\x02\nHello Zoe!\nWhat is your favorite animal? \x01cat\x02\nI like the cat too.\ncat cat cat\ncat cat cat\ncat cat cat", fr: "Comment tu t'appelles ? \x01Zoé\x02\nBonjour Zoé !\nQuel est ton animal préféré ? \x01chat\x02\nAh, chat ! J'aime bien aussi.\nchat chat chat\nchat chat chat\nchat chat chat" },
  guess: { en: "I am thinking of a number from 1 to 20.\nYour number? \x0110\x02\nHigher!\nYour number? \x0115\x02\nLower!\nYour number? \x0112\x02\nYes! You found it in 3 tries.", fr: "Je pense à un nombre de 1 à 20.\nTon nombre ? \x0110\x02\nC'est plus !\nTon nombre ? \x0115\x02\nC'est moins !\nTon nombre ? \x0112\x02\nOui ! Tu as trouvé en 3 essais." },
  flower: { en: [600, 600, '<path d="M0 0h600v600H0z" fill="#1f3f5b"/><path d="M300 300L300 600" stroke-width="14" stroke-linecap="round" stroke="#2ecc71"/><circle cx="361.7" cy="338.7" r="50" fill="#ff6bb5"/><circle cx="288" cy="359.3" r="50" fill="#ff6bb5"/><circle cx="221.3" cy="321.7" r="50" fill="#ff6bb5"/><circle cx="200.7" cy="248" r="50" fill="#ff6bb5"/><circle cx="238.3" cy="181.3" r="50" fill="#ff6bb5"/><circle cx="312" cy="160.7" r="50" fill="#ff6bb5"/><circle cx="378.7" cy="198.3" r="50" fill="#ff6bb5"/><circle cx="399.3" cy="272" r="50" fill="#ff6bb5"/><circle cx="300" cy="260" r="62" fill="#ffd93d"/>'] },
  fruits: { en: [800, 600, '<path d="M0 0h800v600H0z" fill="#12324a"/><rect x="0" y="580" width="800" height="20" fill="#2ecc71"/><circle cx="191" cy="174.8" r="22" fill="#ff4d4d"/><rect x="350" y="530" width="120" height="45" rx="12" fill="#ff9f43"/><text x="21.8" y="44.6" font-size="30" textLength="120" fill="#fff">Score: 3</text><text x="661.8" y="44.6" font-size="30" textLength="105.9" fill="#fff">Lives: 2</text>'], fr: [800, 600, '<path d="M0 0h800v600H0z" fill="#12324a"/><rect x="0" y="580" width="800" height="20" fill="#2ecc71"/><circle cx="191" cy="174.8" r="22" fill="#ff4d4d"/><rect x="350" y="530" width="120" height="45" rx="12" fill="#ff9f43"/><text x="21.8" y="44.6" font-size="30" textLength="132.4" fill="#fff">Score : 3</text><text x="661.8" y="44.6" font-size="30" textLength="104.1" fill="#fff">Vies : 2</text>'] },
  race: { en: [600, 700, '<path d="M0 0h600v700H0z" fill="#2f8f4e"/><rect x="50" y="0" width="500" height="700" fill="#4a5560"/><rect x="295" y="-32" width="10" height="50" fill="#fff"/><rect x="295" y="68" width="10" height="50" fill="#fff"/><rect x="295" y="168" width="10" height="50" fill="#fff"/><rect x="295" y="268" width="10" height="50" fill="#fff"/><rect x="295" y="368" width="10" height="50" fill="#fff"/><rect x="295" y="468" width="10" height="50" fill="#fff"/><rect x="295" y="568" width="10" height="50" fill="#fff"/><rect x="295" y="668" width="10" height="50" fill="#fff"/><rect x="295" y="768" width="10" height="50" fill="#fff"/><rect x="100" y="476" width="60" height="100" rx="14" fill="#22d3ee"/><rect x="270" y="226" width="60" height="100" rx="14" fill="#22d3ee"/><rect x="440" y="-24" width="60" height="100" rx="14" fill="#22d3ee"/><rect x="270" y="560" width="60" height="100" rx="14" fill="#ff4d4d"/><text x="21.8" y="44.6" font-size="30" textLength="120" fill="#fff">Score: 0</text>'], fr: [600, 700, '<path d="M0 0h600v700H0z" fill="#2f8f4e"/><rect x="50" y="0" width="500" height="700" fill="#4a5560"/><rect x="295" y="-32" width="10" height="50" fill="#fff"/><rect x="295" y="68" width="10" height="50" fill="#fff"/><rect x="295" y="168" width="10" height="50" fill="#fff"/><rect x="295" y="268" width="10" height="50" fill="#fff"/><rect x="295" y="368" width="10" height="50" fill="#fff"/><rect x="295" y="468" width="10" height="50" fill="#fff"/><rect x="295" y="568" width="10" height="50" fill="#fff"/><rect x="295" y="668" width="10" height="50" fill="#fff"/><rect x="295" y="768" width="10" height="50" fill="#fff"/><rect x="100" y="476" width="60" height="100" rx="14" fill="#22d3ee"/><rect x="270" y="226" width="60" height="100" rx="14" fill="#22d3ee"/><rect x="440" y="-24" width="60" height="100" rx="14" fill="#22d3ee"/><rect x="270" y="560" width="60" height="100" rx="14" fill="#ff4d4d"/><text x="21.8" y="44.6" font-size="30" textLength="132.4" fill="#fff">Score : 0</text>'] },
  quiz: { en: "Which planet is the biggest? \x01Jupiter\x02\nYes!\nHow many legs does a spider have? \x018\x02\nYes!\nWhat do bees make? \x01honey\x02\nYes!\nYour score: 3 out of 3\nBravo!", fr: "Quelle est la plus grande planète ? \x01Jupiter\x02\nOui !\nCombien de pattes a une araignée ? \x018\x02\nOui !\nQue fabriquent les abeilles ? \x01du miel\x02\nOui !\nTon score : 3 sur 3\nBravo !" },
  calculator: { en: [340, 330, '<path d="M0 0h340v330H0z" fill="#f4f5f7"/><text x="21.5" y="47.1" font-size="26" textLength="125.4" fill="#1b2330">Calculator</text><rect x="20" y="66" width="300" height="38" rx="8" fill="#cfd5de"/><rect x="21" y="67" width="298" height="36" rx="7" fill="#fff"/><text x="31.9" y="90.6" font-size="16" textLength="14.1" fill="#1b2330">12</text><rect x="20" y="114" width="300" height="38" rx="8" fill="#cfd5de"/><rect x="21" y="115" width="298" height="36" rx="7" fill="#fff"/><text x="31.9" y="138.6" font-size="16" textLength="8.5" fill="#1b2330">5</text><rect x="20" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="21" y="163" width="65.5" height="36" rx="7" fill="#f0f3f8"/><text x="49.9" y="186.6" font-size="16" textLength="7.5" fill="#1b2330">+</text><rect x="97.5" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="98.5" y="163" width="65.5" height="36" rx="7" fill="#fff"/><text x="127" y="186.6" font-size="16" textLength="8.5" fill="#1b2330">−</text><rect x="175" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="176" y="163" width="65.5" height="36" rx="7" fill="#fff"/><text x="204.9" y="186.6" font-size="16" textLength="7.5" fill="#1b2330">×</text><rect x="252.5" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="253.5" y="163" width="65.5" height="36" rx="7" fill="#fff"/><text x="282" y="186.6" font-size="16" textLength="8.5" fill="#1b2330">÷</text><text x="22" y="245.4" font-size="34" textLength="62" fill="#1b2330">= 17</text>'], fr: [340, 330, '<path d="M0 0h340v330H0z" fill="#f4f5f7"/><text x="21.5" y="47.1" font-size="26" textLength="145.3" fill="#1b2330">Calculatrice</text><rect x="20" y="66" width="300" height="38" rx="8" fill="#cfd5de"/><rect x="21" y="67" width="298" height="36" rx="7" fill="#fff"/><text x="31.9" y="90.6" font-size="16" textLength="14.1" fill="#1b2330">12</text><rect x="20" y="114" width="300" height="38" rx="8" fill="#cfd5de"/><rect x="21" y="115" width="298" height="36" rx="7" fill="#fff"/><text x="31.9" y="138.6" font-size="16" textLength="8.5" fill="#1b2330">5</text><rect x="20" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="21" y="163" width="65.5" height="36" rx="7" fill="#f0f3f8"/><text x="49.9" y="186.6" font-size="16" textLength="7.5" fill="#1b2330">+</text><rect x="97.5" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="98.5" y="163" width="65.5" height="36" rx="7" fill="#fff"/><text x="127" y="186.6" font-size="16" textLength="8.5" fill="#1b2330">−</text><rect x="175" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="176" y="163" width="65.5" height="36" rx="7" fill="#fff"/><text x="204.9" y="186.6" font-size="16" textLength="7.5" fill="#1b2330">×</text><rect x="252.5" y="162" width="67.5" height="38" rx="8" fill="#cfd5de"/><rect x="253.5" y="163" width="65.5" height="36" rx="7" fill="#fff"/><text x="282" y="186.6" font-size="16" textLength="8.5" fill="#1b2330">÷</text><text x="22" y="245.4" font-size="34" textLength="62" fill="#1b2330">= 17</text>'] },
  music: { en: [640, 300, '<path d="M0 0h640v300H0z" fill="#000"/><circle cx="60" cy="216.6" r="20" fill="#ff4d4d"/><circle cx="125" cy="194.2" r="20" fill="#ff9f43"/><circle cx="190" cy="169" r="38" fill="#ffd93d"/><circle cx="255" cy="216.6" r="20" fill="#ff4d4d"/><circle cx="320" cy="169" r="20" fill="#ffd93d"/><circle cx="385" cy="155.7" r="20" fill="#2ecc71"/><circle cx="450" cy="125.6" r="20" fill="#3b82f6"/><circle cx="515" cy="155.7" r="20" fill="#2ecc71"/><circle cx="580" cy="125.6" r="20" fill="#3b82f6"/>'] },
};

// ---- a program in an address

const B64 = { "+": "-", "/": "_", "=": "" }, squeeze = async (stream, bytes) => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());
async function pack(value) {
  const bytes = await squeeze(new CompressionStream("deflate-raw"), new TextEncoder().encode(JSON.stringify(value)));
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/[+/=]/g, c => B64[c]);
}
async function unpack(s) {
  if (s.length > 20000) throw new Error("too big"); // `share` stops at 6000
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
    $("kept").textContent = !onComputer ? t("keptHere") : this.dirty ? t("unsaved") : t("saved", this.file);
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

  /** The ready projects, and those of this browser: the list, and a picture of the chosen one. */
  gallery(chosen = "fruits") {
    const box = $("gallery"), { words, language } = this.app, shut = () => box.close();
    const list = [
      { id: "", name: t("empties"), says: t("emptyIdea"), small: el("span.picture", {}, icon("plus")), big: el("span.picture", {}, icon("plus")), open: () => this.add(t("untitled"), "") },
      ...STARTS.map(id => {
        const what = PICTURES[id][language] ?? PICTURES[id].en, [name, says] = words.start[id];
        return { id, name, says, small: picture(what, true), big: picture(what), open: async () => this.add(name, await (await fetch(`start/${language}/${id}.coli`)).text()) };
      }),
      ...(onComputer ? [] : this.list()).map(p => ({ id: p.id, name: p.name, says: "", mine: p, small: el("span.picture", {}, icon("text")), big: code(kept(TEXT + p.id) ?? ""), open: () => this.open(p) })),
    ];
    const go = x => { shut(); x.open(); };
    const choose = x => {
      for (const i of list) i.line.setAttribute("aria-current", String(i === x));
      const ask = () => what.replaceChildren(el("p", {}, t("removeSure", x.name)), el("button", { type: "button", onclick: () => choose(x) }, t("cancel")), el("button.main.bad", { type: "button", onclick: async () => { await this.remove(x.mine); this.gallery(); } }, icon("bin"), t("remove")));
      what.replaceChildren(el("div", {}, el("h3", {}, x.name), x.says && el("p", {}, x.says)),
        ...x.mine ? [el("button", { type: "button", onclick: ask }, icon("bin"), t("removeProject"))] : [],
        el("button.main", { type: "button", onclick: () => go(x) }, t("openIt")));
      show.replaceChildren(x.big);
    };
    for (const x of list) x.line = el("button.idea", { type: "button", onclick: () => choose(x), ondblclick: () => go(x) }, x.small, el("span", {}, el("b", {}, x.name), x.says && el("small", {}, x.says)));
    const show = el("div.show"), what = el("footer"), mine = list.findIndex(x => x.mine), lines = list.map(x => x.line);
    if (mine > 0) lines.splice(mine, 0, el("h3", {}, t("projects")));
    const names = el("div.names", { onkeydown: e => {
      const to = { ArrowDown: 1, ArrowUp: -1 }[e.key], at = list.findIndex(x => x.line === e.target);
      if (!to || at < 0) return;
      e.preventDefault();
      const x = list[at + to];
      if (x) { choose(x); x.line.focus(); }
    } }, ...lines);
    box.className = "";
    box.replaceChildren(el("header", {}, el("h2", {}, t("examples")), el("button.round", { type: "button", title: t("close"), "aria-label": t("close"), onclick: shut }, icon("close"))), names, show, what);
    const first = list.find(x => x.id === chosen) ?? list[0];
    choose(first);
    if (!box.open) box.showModal();
    first.line.focus();
    box.onclick = e => { if (e.target === box && e.clientY < box.getBoundingClientRect().top) shut(); };
  }
}
/** A picture of PICTURES. `small`: only the top left corner of what is written, else nobody could read it. */
function picture(what, small) {
  const box = el("span.picture", { "aria-hidden": "true" }), says = typeof what === "string";
  if (says && !small) return el("pre.says", {}, ...what.split(/(\x01.*?\x02)/).map(x => x[0] === "\x01" ? el("b", {}, x.slice(1, -1)) : x));
  const lines = says && what.replace(/[\x01\x02]/g, "").split("\n").slice(0, 6).map((l, i) => `<text x="16" y="${42 + i * 34}">${l.replace(/&/g, "&amp;").replace(/</g, "&lt;")}</text>`).join("");
  box.innerHTML = says ? `<svg class="says" viewBox="0 0 320 240">${lines}</svg>` : `<svg viewBox="0 0 ${what[0]} ${what[1]}"${small ? ' preserveAspectRatio="xMidYMin slice"' : ""}>${what[2]}</svg>`;
  return box;
}
function code(text) {
  const box = el("pre.says.code");
  box.innerHTML = paint(text);
  return box;
}

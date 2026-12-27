// The program as text, next to the blocks. It can be changed: when it is right, the blocks follow.

import { $, el, t } from "./ui.js";

const KEYS = new Set("if else elif while repeat for in func thing return break continue and or not true false global self try catch to step import use as parallel match pass".split(" "));
const esc = s => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
/** The colors of a program, like on the page to try Colibri. */
export function paint(text) {
  return text.replace(/("""[^]*?(?:"""|$)|"(?:\\[^]|\{[^}\n]*\}|[^"\\\n])*"?|'(?:\\[^]|[^'\\\n])*'?)|(#.*)|(\b\d[\d._]*)|([\p{L}_][\p{L}\p{N}_]*)(?=(\s*\()?)|([&<])/gu, (m, s, c, n, w, call, x) =>
    s ? `<span class=s>${esc(s)}</span>` : c ? `<span class=c>${esc(c)}</span>` : n ? `<span class=n>${n}</span>` : w ? KEYS.has(w) ? `<span class=k>${w}</span>` : call ? `<span class=f>${w}</span>` : w : esc(x));
}

export class Text {
  /** `changed(text)` is called a short time after somebody typed. */
  constructor(changed) {
    this.box = $("code");
    this.changed = changed;
    this.lines = new Map(); // block -> line
    this.box.addEventListener("input", () => { this.look(); this.point(0); this.mistake(null); clearTimeout(this.timer); this.timer = setTimeout(() => this.send(), 260); });
    this.box.addEventListener("blur", () => this.send());
    this.box.addEventListener("keydown", e => this.key(e));
  }
  get value() { return this.box.value; }
  get isOpen() { return document.activeElement === this.box; }
  send() {
    clearTimeout(this.timer);
    if (this.box.value !== this.last) this.changed(this.last = this.box.value);
  }
  put(text, lines) {
    this.lines = new Map(lines);
    if (this.box.value !== text) { this.box.value = text; this.look(); }
    this.last = text;
  }
  look() {
    const text = this.box.value;
    $("look").innerHTML = paint(text) + "\n";
    $("numbers").textContent = text.split("\n").map((_, i) => i + 1).slice(0, text.endsWith("\n") ? -1 : undefined).join("\n") || "1";
  }
  /** Shows the line of a block. */
  point(id) {
    const line = this.lines.get(id), mark = $("mark");
    mark.hidden = !line;
    if (!line) return;
    mark.style.setProperty("--line", line - 1);
    if (this.isOpen) return;
    const pane = $("edit"), tall = parseFloat(getComputedStyle(this.box).lineHeight), y = (line - 1) * tall;
    if (y < pane.scrollTop || y > pane.scrollTop + pane.clientHeight - tall * 3) pane.scrollTo({ top: Math.max(0, y - pane.clientHeight / 3), behavior: "smooth" });
  }
  blockAt(line) {
    let best = 0, at = 0;
    for (const [id, l] of this.lines) if (l <= line && l > at) { best = id; at = l; }
    return best;
  }
  mistake(m) {
    const box = $("wrong"), line = $("badline");
    box.hidden = line.hidden = !m;
    if (!m) return;
    line.style.setProperty("--line", m.line - 1);
    box.replaceChildren(el("b", {}, t("line", m.line)), m.message, ...m.hint ? [el("br"), el("span", {}, t("hint") + m.hint)] : [], el("small", {}, t("textBad")));
  }
  key(e) {
    e.stopPropagation();
    const c = this.box, { value: v, selectionStart: a, selectionEnd: b } = c, from = v.lastIndexOf("\n", a - 1) + 1;
    const put = x => { e.preventDefault(); document.execCommand("insertText", false, x); };
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); this.send(); $("run").click(); }
    else if (e.key === "Tab" && !e.shiftKey && !e.altKey && a === b) put("    ");
    else if (e.key === "Tab" && e.shiftKey && v.slice(from).startsWith("    ")) { e.preventDefault(); c.setSelectionRange(from, from + 4); document.execCommand("delete"); c.setSelectionRange(Math.max(from, a - 4), Math.max(from, a - 4)); }
    else if (e.key === "Enter") {
      const line = v.slice(from, a), more = /^\s*((if|else|elif|while|repeat|for|func|thing|try|catch)\b|match\s+["'\w])/.test(line) ? "    " : "";
      put("\n" + line.match(/^ */)[0] + more);
    } else if (e.key === "Backspace" && a === b && a > from && /^( {4})+$/.test(v.slice(from, a))) { e.preventDefault(); c.setSelectionRange(a - 4, a); document.execCommand("delete"); }
    else if (e.key === "Escape") $("canvas").focus();
  }
}

// The program step by step: the block that runs lights up, as slowly as wanted, next to the values of
// the variables. The interpreter gives some hundreds of steps at once (src/trace.rs), and this shows them:
// so going back is easy.

import { $, el, icon, keep, kept, t } from "./ui.js";

const PAUSES = [1800, 900, 420, 160, 45]; // milliseconds, from the snail to the hare
const COUNT = 300;
const MOST = 20000; // steps that are kept

export class Steps {
  constructor(app, result) {
    this.app = app;
    this.result = result;
    this.speed = Math.min(+(kept("blockibri speed") ?? 1), PAUSES.length - 1);
  }
  async start(text, name) {
    Object.assign(this, { text, name, all: [], raw: 0, late: "", at: -1, end: null, answers: [], typed: new Map(), asking: null, run: {}, last: null, seed: Math.random(), time: Date.now() / 1000, alive: true });
    const d = new Date(), two = n => String(n).padStart(2, "0");
    this.date = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
    this.panel();
    $("steps").hidden = false;
    this.window = /^\s*import\b.*\b(game|ui)\b/m.test(text);
    this.play(true); // at once: the user can press Pause before the first step is there
    await this.move(1);
    if (this.playing && this.alive) this.play(true); // the first step stays as long as the others
  }
  /** The next steps, from the interpreter. */
  async more() {
    if (this.end?.end !== "more" && this.end) return;
    const asked = this.asking ??= this.app.engine.steps([[this.seed, this.time, this.raw, COUNT, this.date].join(" "), this.text, ...this.answers].join("\0"), this.name);
    const news = await asked;
    if (this.asking !== asked || !this.alive) return; // somebody else took it, or it is of the program before
    this.asking = null;
    if (!news.steps) { this.result.mistake(news.crashed ? { message: t("noSteps") } : news.mistake ?? { message: news.error || t("lost") }); this.play(false); this.stop(); return this.result.end(); }
    this.raw += news.steps.length;
    for (const s of news.steps) {
      s.out = this.late + s.out;
      this.late = "";
      if (s.file) this.late = s.out; // a line of another file has no block
      else this.all.push(s);
    }
    this.end = news;
    news.out = this.late + news.out;
    if (this.all.length > MOST) news.end = "far";
  }

  // ---- moving

  play(on = !this.playing) {
    clearTimeout(this.timer);
    this.playing = on;
    $("play").replaceChildren(icon(on ? "pause" : "run"));
    $("play").title = $("play").ariaLabel = t(on ? "pause" : "goOn");
    if (on) this.timer = setTimeout(async () => { await this.move(1); if (this.playing && this.alive) this.play(true); }, PAUSES[this.speed]);
  }
  /** One after the other: a button pressed while we wait for the interpreter is not lost. */
  move(by) {
    const { run } = this;
    return this.last = Promise.resolve(this.last).then(() => run === this.run && this.go(by));
  }
  async go(by) {
    const { run } = this;
    if (!this.alive) return;
    if (this.app.text.value !== this.text) return this.result.stop(); // the program is not the same any more
    if (by > 0 && this.at + 1 >= this.all.length) await this.more();
    if (run !== this.run || !this.alive) return;
    const next = this.at + by;
    if (next < 0) return;
    if (next < this.all.length) this.at = next;
    else if (this.finish()) return;
    this.show();
    if (by > 0 && this.at > this.all.length - 60 && this.end.end === "more") this.more();
  }
  /** After the last step. True: nothing more to show. */
  finish() {
    const { end } = this;
    this.play(false);
    this.over = true;
    this.show();
    if (end.end === "ask") this.result.wait();
    else if (end.end === "fail") this.result.mistake({ line: end.line, file: end.file ? " " : "", message: end.message });
    else this.result.state(t(end.end === "far" ? "far" : "done"), "good");
    return true;
  }
  /** An answer: the program goes on from there. */
  type(answer) {
    this.answers.push(answer);
    this.typed.set(this.all.length, (this.typed.get(this.all.length) ?? "") + this.end.out + "\0" + answer + "\n");
    this.end = null;
    $("ask").hidden = true;
    this.move(1).then(() => this.play(true));
  }
  stop() {
    this.alive = this.playing = false;
    this.asking = null;
    clearTimeout(this.timer);
    this.light(null);
    for (const b of $("steps").querySelectorAll("button,input")) b.disabled = true;
  }

  // ---- showing

  panel() {
    const button = (id, name, key, f) => el("button.round", { id, type: "button", title: t(key), "aria-label": t(key), onclick: f }, icon(name));
    const speed = el("input", { type: "range", min: 0, max: PAUSES.length - 1, value: this.speed, title: t("speed"), "aria-label": t("speed"), oninput: e => { this.speed = +e.target.value; keep("blockibri speed", this.speed); if (this.playing) this.play(true); } });
    $("steps").replaceChildren(
      el("div.moves", {}, button("back", "back", "back", () => { this.play(false); this.move(this.over ? 0 : -1); }), button("play", "pause", "pause", () => this.play()), button("forward", "forward", "nextStep", () => { this.play(false); this.move(1); }),
        el("span.speed", {}, icon("snail"), speed, icon("hare"))),
      el("div", { id: "values" }));
  }
  show() {
    if (this.over && this.at < this.all.length - 1) this.over = false;
    const { all, at } = this, s = all[at], out = $("out");
    // what was shown up to here
    out.replaceChildren();
    this.result.room = 0;
    this.result.fresh = false;
    if (this.window) this.result.say("note", t("stepWindow") + "\n");
    for (let i = 0; i <= at; i++) {
      const before = this.typed.get(i);
      if (before) for (const line of before.split("\n").slice(0, -1)) { const [asked, answer] = line.split("\0"); this.result.say("", asked + (answer === undefined ? "\n" : "")); if (answer !== undefined) this.result.say("me", answer + "\n"); }
      const text = before && all[i].out.startsWith(before.split("\0")[0]) ? all[i].out.slice(before.split("\0")[0].length) : all[i].out;
      this.result.say("", text);
    }
    if (this.over) this.result.say("", this.end.out);
    this.result.state(this.over ? "" : t("step", at + 1));
    this.result.forget();
    if (!s) return;
    this.light(this.over && this.end.end !== "ask" ? null : s.line);
    const old = this.shown ?? {}, now = {};
    const group = (title, list) => list.length ? [title && el("h3", {}, title), ...list.map(v => {
      const key = title + " " + v.name;
      now[key] = v.value;
      return this.variable(v, key in old ? old[key] !== v.value : Object.keys(old).length > 0);
    })] : [];
    const inside = s.calls.length ? group(t("inFunction", s.calls[s.calls.length - 1]), s.inside) : [];
    $("values").replaceChildren(...inside.filter(Boolean), ...group(s.calls.length ? t("mainProgram") : "", s.main).filter(Boolean));
    this.shown = now;
  }
  variable(v, fresh) {
    const box = v.kind === "list" || v.kind === "map" || v.kind === "thing"
      ? el("span.items", {}, ...v.inside.slice(0, 12).map(([name, value]) => el("i", {}, el("small", {}, name), value)), v.inside.length > 12 && "…", !v.inside.length && t("emptyList"))
      : el("span.is-" + v.kind, {}, v.value);
    return el("div.variable" + (fresh ? ".fresh" : ""), {}, el("b", {}, v.name), box);
  }
  /** The block of this line. */
  light(line) {
    this.lit?.classList.remove("now");
    const { app } = this, id = line && app.text.blockAt(line);
    this.lit = id && document.getElementById("b" + id);
    if (!this.lit) return;
    this.lit.classList.add("now");
    app.text.point(id);
    app.reveal(this.lit);
  }
}

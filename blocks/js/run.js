// The result: what the program shows, the answers it asks for, and its mistakes, that are also
// shown next to the block where they are.

import { onComputer } from "./engine.js";
import { click } from "./edit.js";
import * as M from "./model.js";
import { $, el, icon, t } from "./ui.js";
import * as stage from "./stage.js";
import { Steps } from "./steps.js";

const MOST = 60000; // only the end of a very long result is kept

export class Result {
  constructor(app) {
    this.app = app;
    this.steps = new Steps(app, this);
    this.clear();
    $("ask").onsubmit = e => {
      e.preventDefault();
      if (!this.going) return;
      const a = $("answer").value.replace(/\0/g, "");
      if (this.going !== this.steps) this.say("me", a + "\n");
      if (!onComputer) $("ask").hidden = true;
      $("answer").value = "";
      this.state(t("running"));
      this.going.type(a);
    };
    $("answer").onkeydown = e => e.stopPropagation();
    document.addEventListener("lost", () => { this.end(); this.say("bad", t("lost") + "\n"); });
  }
  clear() {
    this.room = 0;
    stage.hide();
    $("steps").hidden = true;
    document.body.classList.remove("stepping");
    $("out").replaceChildren(el("button.calm", { type: "button", onclick: () => this.app.run() }, icon("run"), el("span", {}, t("ready"))));
    this.fresh = true;
    this.state("");
    this.forget();
  }
  state(text, kind = "") { $("state").textContent = text; $("state").className = kind; }
  say(kind, text) {
    if (!text) return;
    const out = $("out");
    if (this.fresh) { out.replaceChildren(); this.fresh = false; }
    const low = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
    out.append(kind ? el("span." + kind, {}, text) : text);
    this.room += text.length;
    while (this.room > MOST && out.childNodes.length > 1) { this.room -= out.firstChild.textContent.length; out.firstChild.remove(); }
    if (low) out.scrollTop = out.scrollHeight;
    if (!$("messages").contains(out) || !$("messages").hidden) return;
    if (kind === "bad") this.app.dock("messages");
    else if (kind !== "note") $("tab-messages").lastElementChild.hidden = false;
  }

  /** Runs this text, or shows it `slowly`, step by step. */
  async start(text, name, slowly) {
    this.clear();
    const { engine, store } = this.app, check = await engine.check(text, name);
    if (check.mistake) return this.mistake(check.mistake, true);
    if (slowly) {
      this.going = this.steps;
      this.app.running(true);
      document.body.classList.add("stepping");
      return this.steps.start(text, name);
    }
    const window = /^\s*import\b.*\b(game|ui)\b/m.test(text), inPage = window && !onComputer;
    let asks = false;
    M.each(store.root, n => { asks ||= n.kind === "call" && n.text === "ask"; });
    if (inPage && !stage.canPlay) {
      this.fresh = false;
      $("out").replaceChildren();
      return stage.sorry($("out"));
    }
    if (inPage) await stage.ready();
    this.fresh = true;
    $("out").replaceChildren();
    let bad = "";
    this.going = engine.run(text, {
      out: x => this.say("", x),
      bad: x => { bad += x; this.say("bad", x); },
      ask: () => this.wait(),
      window: m => stage.happened(m),
      lost: () => { this.end(); this.say("bad", t(onComputer ? "lost" : "noBrowser") + "\n"); this.state(""); },
      end: code => {
        this.end();
        if (code && bad) { const line = +(bad.match(/(?:line|ligne|línea) (\d+)/)?.[1] ?? 0), file = / (?:in|dans|en) /.test(bad.split(":")[0]); if (line && !(file && !bad.includes(name))) this.point(line, bad.split("\n")[0].replace(/^[^:]*: /, "")); }
        if (this.fresh && !code) this.say("note", t(window ? "done" : "nothingShown"));
        this.state(t(code ? "failed" : "done"), code ? "bad" : "good");
      },
    }, name);
    if (inPage) stage.connect(this.going.tell);
    this.app.running(true);
    this.state(t("running"));
    if (window && onComputer) this.say("note", t("window") + "\n");
    if (asks && onComputer) this.wait(); // there, nobody says when it waits
  }
  wait() {
    if ($("messages").contains($("ask"))) this.app.dock("messages");
    $("ask").hidden = false;
    this.state(t("waiting"), "good");
    $("answer").focus({ preventScroll: true });
  }
  end() {
    this.going = null;
    stage.stop();
    $("ask").hidden = true;
    this.app.running(false);
  }
  /** On the computer, a promise: the next program must wait for it. */
  stop() {
    if (!this.going) return;
    const stopped = this.going.stop();
    this.end();
    if ($("steps").hidden) this.say("note", "\n" + t("stopped"));
    this.state(t("stopped"));
    return stopped;
  }

  mistake(m, alone) {
    if (alone) { $("out").replaceChildren(); this.fresh = false; }
    const place = m.file ? t("lineOf", m.file, m.line) + " " : m.line ? t("line", m.line) : "";
    this.say("bad", place + m.message + "\n");
    if (m.hint) this.say("note", t("hint") + m.hint + "\n");
    this.state(t("failed"), "bad");
    if (!m.file && m.line) this.point(m.line, m.message, m.hint);
  }
  /** The mistake, next to its block. */
  point(line, message, hint) {
    this.forget();
    const id = this.app.text.blockAt(line), e = document.getElementById("b" + id);
    if (!e) return;
    const row = e.querySelector(".row") ?? e;
    e.classList.add("wrong");
    this.bubble = el("div.bubble", { role: "alert" }, icon("wrong"), el("div", {}, message, hint && el("small", {}, hint), this.repair(id, message)), el("button", { type: "button", "aria-label": t("close"), onclick: () => this.forget() }, icon("close")));
    row.after(this.bubble);
    this.wrong = e;
    this.app.reveal(e);
  }
  /** A name that nobody made yet: one click makes the variable. */
  repair(id, message) {
    const { store } = this.app, name = message.match(/^`([\p{L}_][\p{L}\p{N}_]*)`/u)?.[1], line = M.place(store.root, id)?.node;
    let used = false;
    if (line) M.each({ ...line, body: undefined, next: undefined }, n => { used ||= n.kind === "name" && n.text === name; });
    if (!used || M.names(store.root).variables.has(name)) return null;
    return el("button.fix", { type: "button", onclick: () => {
      const start = M.make("set", undefined, [M.make("name", name), M.make("text", "")]);
      this.forget();
      store.commit(M.insert(store.root, 0, "body", M.top(store.root), [start]), { select: start.id });
      requestAnimationFrame(() => click(document.getElementById("b" + start.args[1].id)));
    } }, t("makeIt", name));
  }
  forget() {
    this.bubble?.remove();
    this.wrong?.classList.remove("wrong");
    this.bubble = this.wrong = null;
  }
}

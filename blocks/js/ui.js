// Small tools for the page: elements, windows that open next to something, messages, little sounds.

export const $ = id => document.getElementById(id);

/** el("div.line.big", { title: "x", data: { id: 3 }, onclick }, child, "text") */
export function el(what, about = {}, ...inside) {
  const [tag, ...classes] = what.split("."), e = document.createElement(tag);
  if (classes.length) e.className = classes.join(" ");
  for (const [k, v] of Object.entries(about)) {
    if (v === undefined || v === false) continue;
    if (k === "data") Object.assign(e.dataset, v);
    else if (k.startsWith("on")) e[k] = v;
    else e.setAttribute(k, v === true ? "" : v);
  }
  e.append(...inside.filter(x => x !== false && x !== undefined && x !== null && x !== ""));
  return e;
}

let words = { ui: {} };
export function speak(w) { words = w; }
/** t("saved", "game.coli") */
export const t = (key, ...values) => (words.ui[key] ?? key).replace(/\{(\d)\}/g, (_, i) => values[i]);

export const icon = name => {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg"), u = document.createElementNS("http://www.w3.org/2000/svg", "use");
  s.setAttribute("class", "icon");
  s.setAttribute("aria-hidden", "true");
  u.setAttribute("href", "#i-" + name);
  s.append(u);
  return s;
};

// ---- a small window next to something: only one at a time

let open = null;
/** `fill(box, close)` puts what is inside. */
export function popup(anchor, fill, { onclose, wide = false, label = "" } = {}) {
  close();
  const box = el("div.popup" + (wide ? ".wide" : ""), { role: "dialog", "aria-label": label || undefined });
  const back = document.activeElement;
  open = { box, anchor, onclose, back };
  $("over").append(box);
  fill(box, close);
  settle();
  requestAnimationFrame(() => box.classList.add("there"));
  return box;
}
/** Under what it belongs to if there is room, else above; always inside the page. */
export function settle() {
  if (!open) return;
  const { box, anchor } = open, a = anchor.getBoundingClientRect?.() ?? anchor, { offsetWidth: w, offsetHeight: h } = box, gap = 8;
  const below = a.bottom + gap + h <= innerHeight - gap || a.top < innerHeight / 2;
  const top = below ? a.bottom + gap : a.top - gap - h;
  box.style.left = Math.max(gap, Math.min(a.left, innerWidth - w - gap)) + "px";
  box.style.top = Math.max(gap, Math.min(top, innerHeight - h - gap)) + "px";
  box.style.transformOrigin = `${Math.max(0, a.left - parseFloat(box.style.left)) + 12}px ${below ? "0" : "100%"}`;
}
export function close() {
  if (!open) return;
  const { box, onclose, back } = open;
  open = null;
  box.remove();
  onclose?.();
  if (back?.isConnected && !document.activeElement?.closest("input,textarea")) back.focus({ preventScroll: true });
}
export const popupIsOpen = () => !!open;
addEventListener("pointerdown", e => { if (open && !open.box.contains(e.target) && !(open.anchor.contains?.(e.target))) close(); }, true);
addEventListener("resize", settle);

/** Lines to click on: [text, action, { icon, color, on, off }]; null is a line across. */
export function menu(anchor, items, options) {
  return popup(anchor, (box, shut) => {
    box.setAttribute("role", "menu");
    for (const it of items.filter(x => x !== false)) {
      if (!it) { box.append(el("hr")); continue; }
      const [text, act, about = {}] = it;
      box.append(el("button.item" + (about.on ? ".on" : ""), { type: "button", role: "menuitem", disabled: about.off, onclick() { shut(); act(); } }, about.icon && icon(about.icon), about.color && el("i.dot", { style: `background:${about.color}` }), el("span", {}, text), about.keys && el("kbd", {}, about.keys)));
    }
    box.onkeydown = e => {
      const list = [...box.querySelectorAll("button:not(:disabled)")], at = list.indexOf(document.activeElement);
      const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: -1 }[e.key];
      if (to !== undefined) { e.preventDefault(); list.at(to % list.length)?.focus(); }
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); shut(); }
    };
    requestAnimationFrame(() => (box.querySelector(".on") ?? box.querySelector("button"))?.focus({ preventScroll: true }));
  }, options);
}

/** Asks for one word. `wrong(text)` says why it can't be this one. */
export function askName(anchor, title, start, wrong, done) {
  popup(anchor, (box, shut) => {
    const input = el("input", { value: start, spellcheck: "false", autocapitalize: "off", autocomplete: "off", "aria-label": title }), why = el("p.why", { role: "alert" });
    const go = () => { const v = input.value.trim(), w = wrong(v); why.textContent = w ?? ""; if (w) { input.focus(); settle(); } else { shut(); done(v); } };
    box.append(el("form.name", { onsubmit(e) { e.preventDefault(); go(); } }, el("label", {}, title), input, el("button.main", {}, t("ok"))), why);
    input.onkeydown = e => { e.stopPropagation(); if (e.key === "Escape") shut(); };
    requestAnimationFrame(() => { input.focus(); input.select(); });
  });
}

/** A line between two panels: the mouse, a finger or the arrows move it, and two clicks put it back.
 *  `size()` is the size of the panel now, `limits()` its smallest and its biggest, `put(size)` changes it. */
export function grip(line, { upright = true, sign = 1, size, limits, put }) {
  const at = e => upright ? e.clientX : e.clientY;
  const tell = () => ["min", "max", "now"].forEach((k, i) => line.setAttribute("aria-value" + k, Math.round([...limits(), size()][i])));
  const go = v => { const [low, high] = limits(); put(Math.max(low, Math.min(high, v))); tell(); };
  const back = () => { put(null); tell(); };
  line.setAttribute("role", "separator");
  line.setAttribute("aria-orientation", upright ? "vertical" : "horizontal");
  line.tabIndex = 0;
  line.onpointerdown = e => {
    if (e.button) return;
    e.preventDefault();
    const from = at(e), was = size();
    try { line.setPointerCapture(e.pointerId); } catch {}
    line.classList.add("moves");
    line.onpointermove = m => go(was + sign * (at(m) - from));
    line.onpointerup = line.onpointercancel = () => { line.onpointermove = null; line.classList.remove("moves"); };
  };
  line.ondblclick = back;
  line.onkeydown = e => {
    const by = { ArrowLeft: -16, ArrowUp: -16, ArrowRight: 16, ArrowDown: 16 }[e.key], [low, high] = limits();
    if (by) go(size() + sign * by);
    else if (e.key === "Home" || e.key === "End") go(e.key === "Home" ? low : high);
    else if (e.key === "Enter") back();
    else return;
    e.preventDefault();
  };
  line.onfocus = tell;
  tell();
}

/** A short message at the bottom, with something to do if needed. */
let timer;
export function toast(text, action, act) {
  const box = $("toast");
  clearTimeout(timer);
  box.replaceChildren(el("span", {}, text), ...action ? [el("button", { type: "button", onclick() { box.classList.remove("there"); act(); } }, action)] : []);
  box.classList.add("there");
  timer = setTimeout(() => box.classList.remove("there"), action ? 6000 : 2600);
}

// ---- little sounds, only when somebody asks for them

let sounds = null;
export const keep = (name, value) => { try { value === undefined ? localStorage.removeItem(name) : localStorage.setItem(name, value); } catch {} };
export const kept = name => { try { return localStorage.getItem(name); } catch { return null; } };
export const soundsOn = () => kept("blockibri sounds") === "on";
export function sound(note, long = .05) {
  if (!soundsOn()) return;
  sounds ??= new AudioContext();
  const o = sounds.createOscillator(), g = sounds.createGain(), now = sounds.currentTime;
  o.type = "triangle";
  o.frequency.value = note;
  g.gain.setValueAtTime(.08, now);
  g.gain.exponentialRampToValueAtTime(.001, now + long);
  o.connect(g).connect(sounds.destination);
  o.start();
  o.stop(now + long);
}
const mac = /Mac|iP/.test(navigator.platform);
/** The keys of this computer: "Ctrl D" is ⌘D on a Mac. */
export const keyName = k => mac ? k.replace("Ctrl ", "⌘").replace("Alt ", "⌥ ").replace(/^(Delete|Suppr)$/, "⌫") : k;
/** One thing at a time on the screen: see the end of style.css. */
export const phone = matchMedia("(max-width:700px)");
export const calm = matchMedia("(prefers-reduced-motion: reduce)");

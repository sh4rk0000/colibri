// The first program, in three steps. Each step waits until it is really done.

import * as M from "./model.js";
import { $, el, keep, t } from "./ui.js";

let now = null;
export const step = () => now?.step ?? -1;

export async function start(app) {
  stop();
  if (app.store.root.body.length) await app.projects.add(t("untitled"), "");
  app.palette.show("show");
  now = { app, step: 0 };
  show();
}
export function stop() {
  if (!now) return;
  cancelAnimationFrame(now.frame);
  now.box?.remove();
  now.ring?.remove();
  now = null;
  keep("blockibri tour", "seen");
}
/** Something happened: is the step done? */
export function tell(what) {
  if (!now || what !== ["dropped", "typed", "ran"][now.step]) return;
  now.step++;
  now.step === 3 ? setTimeout(finish, 900) : setTimeout(show, 250);
}
const target = () => {
  const { app, step } = now, phone = matchMedia("(max-width:700px)").matches;
  if (step === 0) return phone && !document.body.classList.contains("sheet") ? $("open") : $("shelf").querySelector(".example > div");
  if (step === 1) { let id = 0; M.each(app.store.root, n => { if (!id && (n.kind === "text")) id = n.id; }); return document.getElementById("b" + id); }
  return phone ? $("go") : $("run");
};
function show() {
  if (!now) return;
  cancelAnimationFrame(now.frame);
  const [title, text] = now.app.words.tour[now.step];
  now.box?.remove();
  now.ring?.remove();
  now.ring = el("div.ring", { "aria-hidden": "true" });
  now.box = el("div.tour", { role: "status" }, el("img", { src: "../icon.svg", alt: "", width: 52, height: 52 }), el("div", {}, el("b", {}, title), el("p", {}, text),
    el("footer", {}, el("span.dots", { "aria-label": `${now.step + 1} / 3` }, ...[0, 1, 2].map(i => el("i" + (i <= now.step ? ".on" : "")))), el("button", { type: "button", onclick: stop }, t("skip")))));
  $("over").append(now.ring, now.box);
  follow();
}
/** The bird stays next to what must be done, even when the page moves. */
function follow() {
  if (!now) return;
  const e = target(), { box, ring } = now, hide = document.body.classList.contains("dragging") || !e;
  box.classList.toggle("away", hide);
  ring.hidden = hide;
  if (!hide) {
    const r = e.getBoundingClientRect(), w = box.offsetWidth, h = box.offsetHeight, wide = innerWidth > 700;
    let x = wide ? r.right + 22 : (innerWidth - w) / 2, y = wide ? r.top + r.height / 2 - h / 2 : r.top - h - 16;
    if (x + w > innerWidth - 10) { x = innerWidth - w - 10; y = r.bottom + 18; }
    if (y < 8) y = r.bottom + 16;
    // never over the place where the block goes
    if (now.step === 1) { x = Math.max(8, Math.min(r.left, innerWidth - w - 8)); y = r.bottom + 26; }
    if (now.step === 0 && !wide && document.body.classList.contains("sheet")) y = innerHeight - h - 90;
    if (now.step === 0 && wide) { const c = $("canvas").getBoundingClientRect(); x = c.left + 26; y = c.top + 230; }
    box.style.transform = `translate(${Math.round(x)}px, ${Math.round(Math.max(8, Math.min(y, innerHeight - h - 8)))}px)`;
    Object.assign(ring.style, { transform: `translate(${r.left - 6}px, ${r.top - 6}px)`, width: r.width + 12 + "px", height: r.height + 12 + "px" });
  }
  now.frame = requestAnimationFrame(follow);
}
function finish() {
  if (!now) return;
  const { app } = now, [title, text] = app.words.tourEnd;
  now.ring.remove();
  cancelAnimationFrame(now.frame);
  const box = now.box;
  box.classList.add("end");
  box.style.transform = "";
  box.replaceChildren(el("img", { src: "../icon.svg", alt: "", width: 72, height: 72 }), el("div", {}, el("b", {}, title), el("p", {}, text),
    el("footer", {}, el("button", { type: "button", onclick: stop }, t("close")), el("button.main", { type: "button", onclick() { stop(); app.projects.gallery(); } }, t("examples")))));
}

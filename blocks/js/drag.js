// Moving blocks with the mouse, a finger or a pen. While a block moves the tree doesn't change: the
// block is only hidden where it was, and a picture of it follows the pointer.

import { addLines, addValue, asLine, belongs, isValueBlock } from "./actions.js";
import { fits, single } from "./draw.js";
import * as M from "./model.js";
import { $, calm, close, el, sound } from "./ui.js";

const HOLD = 170; // a finger that stays this long takes the block; one that moves up or down scrolls
let press = null, drag = null;
export const dragging = () => !!drag;

/** `pick(target)` gives { nodes, element, moved } for what can be taken there: `moved` is false for a copy. */
export function takeFrom(box, app, pick) {
  box.addEventListener("pointerdown", e => {
    if (e.button || drag || e.target.closest("input,textarea,.plus")) return;
    const what = pick(e.target, e);
    if (!what) return;
    press = { app, what, x: e.clientX, y: e.clientY, pointer: e.pointerId, touch: e.pointerType === "touch" };
    if (press.touch) press.timer = setTimeout(() => press && lift(press.x, press.y), HOLD);
  });
  box.addEventListener("touchmove", e => { if (drag && e.cancelable) e.preventDefault(); }, { passive: false });
}
const forget = () => { clearTimeout(press?.timer); press = null; };

addEventListener("pointermove", e => {
  if (drag) { if (e.pointerId === drag.pointer) move(e.clientX, e.clientY); return; }
  if (!press || e.pointerId !== press.pointer) return;
  const dx = Math.abs(e.clientX - press.x), dy = Math.abs(e.clientY - press.y);
  if (!press.touch ? dx + dy > 4 : dx > 9 && dx > dy * 1.3) { lift(press.x, press.y); move(e.clientX, e.clientY); }
  else if (press.touch && dy > 9) forget();
});
addEventListener("pointerup", e => { if (drag && e.pointerId === drag.pointer) drop(); forget(); });
addEventListener("pointercancel", () => { forget(); if (drag) end(); });
addEventListener("keydown", e => { if (drag && e.key === "Escape") { e.stopPropagation(); e.preventDefault(); end(); } }, true);
addEventListener("contextmenu", e => { if (drag) e.preventDefault(); });
addEventListener("blur", () => drag && end());

function lift(x, y) {
  const { app, what, pointer, touch } = press, { nodes, element, moved } = what;
  forget();
  close();
  getSelection()?.removeAllRanges();
  const root = app.store.root, first = nodes[0], value = nodes.length === 1 && isValueBlock(first, root) && !(moved && M.place(root, first.id)?.key === "body");
  const from = element.getBoundingClientRect();
  const old = moved ? nodes.map(n => document.getElementById("b" + n.id)).filter(Boolean) : [];
  const size = getComputedStyle($("program")).fontSize;
  const wide = moved ? Math.ceil(from.width) + 1 : $("canvas").clientWidth - 40; // on as many lines as in the program
  const ghost = el("div.ghost" + (value ? ".single" : ""), { style: `font-size:${size};max-width:${wide}px` }, ...(moved ? old.map(o => o.cloneNode(true)) : nodes.map(n => single({ ...n, value }).cloneNode(true))));
  ghost.querySelectorAll("[id]").forEach(g => g.removeAttribute("id"));
  $("over").append(ghost);
  const box = ghost.getBoundingClientRect(), scale = box.width / from.width;
  // a block taken in the list is bigger in the program: keep the pointer at the same place in it
  const gx = Math.min((x - from.left) * scale, box.width - 8), gy = Math.min((y - from.top) * (moved ? 1 : box.height / from.height), 40);
  drag = { app, nodes, first, value, moved, ghost, pointer, touch, old, gx, gy, w: box.width, h: Math.min((ghost.querySelector(".bar") ?? ghost).offsetHeight, 96), back: from, over: null, x, y };
  try { $("over").setPointerCapture(pointer); } catch {}
  old.forEach(o => o.classList.add(value ? "hole" : "gone"));
  document.body.classList.add("dragging", moved ? "taken" : "new");
  measure();
  sound(330);
  navigator.vibrate?.(touch ? 8 : 0);
  move(x, y);
  drag.frame = requestAnimationFrame(scroll);
}

/** Where it can go: all the places are measured once, from the top left corner of what scrolls. */
function measure() {
  const canvas = $("canvas"), c = canvas.getBoundingClientRect(), dx = canvas.scrollLeft - c.left, dy = canvas.scrollTop - c.top;
  const root = drag.app.store.root, rect = e => { const r = e.getBoundingClientRect(); return { left: r.left + dx, right: r.right + dx, top: r.top + dy, bottom: r.bottom + dy }; };
  drag.lines = [];
  drag.places = [];
  const lines = drag.value ? [asLine(drag.first)] : drag.nodes;
  for (const list of canvas.querySelectorAll(".list")) {
    if (list.closest(".gone")) continue;
    const owner = M.place(root, +list.dataset.of).node;
    if (!lines.every(n => belongs(n, owner))) continue;
    const kids = [...list.children].filter(k => k.dataset.line && !k.classList.contains("gone")), box = rect(list);
    kids.forEach(k => { const r = rect(k); drag.lines.push({ list, of: owner.id, before: k, x: r.left, y: r.top }); });
    const last = kids.at(-1);
    drag.lines.push({ list, of: owner.id, before: null, x: last ? rect(last).left : box.left, y: last ? rect(last).bottom : box.top });
  }
  drag.lines.sort((a, b) => a.y - b.y);
  if (drag.value) for (const e of canvas.querySelectorAll("[data-takes]")) {
    if (e.closest(".hole") || !fits(drag.first, e.dataset.takes)) continue;
    drag.places.push({ e, id: +e.dataset.id, ...rect(e), text: e.matches(".text,.join") });
  }
}

function move(x, y) {
  Object.assign(drag, { x, y });
  drag.ghost.style.transform = `translate3d(${x - drag.gx}px, ${y - drag.gy}px, 0)`;
  const canvas = $("canvas"), c = canvas.getBoundingClientRect();
  const px = x - c.left + canvas.scrollLeft, py = y - c.top + canvas.scrollTop, inside = x > c.left && x < c.right && y > c.top && y < c.bottom;
  const covered = document.elementFromPoint(x, y)?.closest(".bin");
  let over = null;
  if (inside && !covered) over = (drag.value && nearestPlace(px, py, px - drag.gx + 10, py - drag.gy + 16)) || nearestLine(px - drag.gx, py - drag.gy);
  document.body.classList.toggle("throwing", drag.moved && !over);
  drag.ghost.classList.toggle("away", !over);
  show(over);
}
const far = (r, x, y) => Math.hypot(Math.max(r.left - x, 0, x - r.right), Math.max(r.top - y, 0, y - r.bottom));
function nearestPlace(x, y, gx, gy) {
  let best = null, cost = 26;
  for (const p of drag.places) {
    // the smallest place wins when one is inside the other
    const d = Math.min(far(p, x, y), far(p, gx, gy)) + Math.min((p.right - p.left) / 4000, .5);
    if (d < cost) { cost = d; best = p; }
  }
  if (!best) return null;
  // a text that already holds values takes one more; a simple text only at its end
  if (best.e.matches(".join")) {
    const piece = document.elementFromPoint(drag.x, drag.y)?.closest(".letters"), { index, gap } = piece?.closest(".join") === best.e ? piece.dataset : {};
    return { place: best, append: true, at: index !== undefined ? +index + 1 : gap !== undefined ? +gap : undefined };
  }
  return { place: best, append: best.text && best.e.textContent !== "" && x > best.right - Math.min(26, (best.right - best.left) * .35) };
}
function nearestLine(x, y) {
  let best = null, cost = Infinity, after = false;
  const now = drag.over?.line, room = drag.value ? 0 : drag.h; // the lines below the open room moved down
  for (const l of drag.lines) {
    const d = Math.abs(l.y + (after ? room : 0) - y) + Math.abs(l.x - x) * .35;
    if (d < cost) { cost = d; best = l; }
    if (l === now) after = true;
  }
  return best && { line: best };
}

const landing = el("div.landing", { "aria-hidden": "true" });
function show(over) {
  const old = drag.over;
  drag.over = over;
  if (old?.place && old.place !== over?.place) old.place.e.classList.remove("aim", "append");
  if (over?.place) { over.place.e.classList.add("aim"); over.place.e.classList.toggle("append", over.append); }
  if (over?.line === old?.line && !!over === !!old && !over?.place) return;
  if (!over?.line) { landing.remove(); return; }
  landing.className = `landing${drag.value ? " thin" : ""} ${[...drag.ghost.firstElementChild.classList].find(c => c.startsWith("f-")) ?? ""}`;
  landing.style.height = drag.value ? "" : drag.h + "px";
  landing.style.width = Math.min(drag.w, 420) + "px";
  over.line.list.insertBefore(landing, over.line.before ?? over.line.list.querySelector(":scope > .hint"));
}

/** Near an edge, the program scrolls. */
function scroll() {
  if (!drag) return;
  const canvas = $("canvas"), c = canvas.getBoundingClientRect(), edge = 56;
  const speed = (at, low, high) => at < low + edge ? -Math.min(1, (low + edge - at) / edge) : at > high - edge ? Math.min(1, (at - high + edge) / edge) : 0;
  // on a phone the bin is at the bottom of the program
  const bin = drag.moved && document.querySelector(".bin").getBoundingClientRect(), bottom = bin && bin.top > c.top + 100 ? Math.min(bin.top, c.bottom) : c.bottom;
  if (drag.x > c.left && drag.x < c.right && drag.y < bottom) {
    const top = canvas.scrollTop, left = canvas.scrollLeft;
    canvas.scrollTop += Math.round(speed(drag.y, c.top, bottom) * 16);
    canvas.scrollLeft += Math.round(speed(drag.x, c.left - edge, c.right) * 12);
    if (canvas.scrollTop !== top || canvas.scrollLeft !== left) move(drag.x, drag.y);
  }
  drag.frame = requestAnimationFrame(scroll);
}

function drop() {
  const { app, nodes, first, value, moved, over } = drag, store = app.store;
  let root = store.root;
  if (!over) {
    if (moved) {
      end(false);
      app.throwAway(nodes.map(n => n.id));
    } else end();
    return;
  }
  const before = +(over.line?.before?.dataset.id ?? 0), of = over.line?.of;
  const target = over.place?.id;
  if (moved) for (const n of nodes) root = M.remove(root, n.id);
  if (over.place) root = addValue(root, first, target, { append: over.append, at: over.at, wrap: !moved }, app.kit);
  else root = addLines(root, value ? [asLine(first)] : nodes, { of, before }, app.kit);
  const from = drag.ghost.getBoundingClientRect();
  end(false);
  store.commit(root, { select: first.id });
  land(document.getElementById("b" + first.id), from);
  sound(520);
  app.dropped?.(moved);
}

/** The block slides from where the pointer left it to its place. */
function land(e, from) {
  if (!e || calm.matches) return;
  const to = e.getBoundingClientRect();
  e.animate([{ transform: `translate(${from.left - to.left}px, ${from.top - to.top}px) rotate(1deg)`, zIndex: 5 }, { transform: "none", zIndex: 5 }], { duration: 130, easing: "cubic-bezier(.2,.8,.3,1)" });
}

/** `back`: the picture goes back to where the block came from. */
function end(back = true) {
  const { ghost, old, value, frame, over, back: home, gx, gy } = drag;
  cancelAnimationFrame(frame);
  over?.place?.e.classList.remove("aim", "append");
  landing.remove();
  drag = null;
  const done = () => { ghost.remove(); old.forEach(o => o.classList.remove(value ? "hole" : "gone")); };
  document.body.classList.remove("dragging", "taken", "new", "throwing");
  if (!back || calm.matches) return done();
  ghost.animate([{}, { transform: `translate3d(${home.left}px, ${home.top}px, 0)`, opacity: old.length ? 1 : 0 }], { duration: 170, easing: "cubic-bezier(.2,.8,.3,1)" }).onfinish = done;
}

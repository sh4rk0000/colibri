// The window of a program with `game` or `ui`, when the page is on the web. The interpreter runs away
// from the page (../worker.js), and ../window.js shows its window here, above what it writes. With
// `coli blocks` none of this is used: programs open real windows.

import { $, el, phone, t } from "./ui.js";

/** The program must stop at each image to hear the keys: only new browsers can stop WebAssembly. */
export const canPlay = !!WebAssembly.Suspending;

/** What an older browser shows instead of the window. */
export function sorry(box) {
  box.append(el("div.stage", {},
    el("div.screen", { "aria-hidden": "true" }, el("i"), el("i"), el("i"), el("img", { src: "../icon.svg", alt: "", width: 84, height: 84 })),
    el("h3", {}, t("noWindow")), el("p", {}, t("noWindowHelp")), el("code", {}, "coli blocks"),
    el("a.button", { href: "https://github.com/sh4rk0000/colibri#start", target: "_blank", rel: "noopener" }, t("getColibri"))));
}

let view = null; // one for ever: it listens to the keys of the whole page
let send = () => {}, last = {};
async function make() {
  await new Promise((go, no) => document.head.append(el("script", { src: "../window.js", onload: go, onerror: no })));
  view = makeWindow({
    screen: $("screen"), typist: $("typist"), keys: $("keys"),
    room: () => [$("result").clientWidth, Math.max($("result").clientHeight - $("enlarge").parentElement.offsetHeight - (beside() ? 0 : 110), 120)], // the title above, on a phone some text below
    mine: () => [$("screen"), $("typist")].includes(document.activeElement),
    call: new Proxy({}, { get: (_, call) => (...args) => send(call, args) }),
    state: () => last,
    grow: () => document.body.classList.contains("big"),
    wake() {}, // what happens wakes the worker
  });
  $("enlarge").onclick = () => enlarge();
}
function enlarge(on = !document.body.classList.contains("big")) {
  document.body.classList.toggle("big", on);
  $("enlarge").title = $("enlarge").ariaLabel = t(on ? "smaller" : "bigger");
  $("enlarge").setAttribute("aria-pressed", String(on));
  dispatchEvent(new Event("resize"));
  if (on) $("screen").focus({ preventScroll: true });
}

/** Next to a window, what the program writes goes in the messages; else it is the result itself. */
const beside = () => $("log").parentElement === $("messages");
function place() {
  const to = $($("stage").hidden || phone.matches ? "result" : "messages");
  if ($("log").parentElement !== to) to.append($("log"));
  $("messages").firstElementChild.hidden = beside();
}
/** The result has the shape of the window, when nobody chose another height. */
let shape = 0;
const fit = () => shape && $("side").style.setProperty("--fit", Math.round($("side").clientWidth * shape) + $("enlarge").parentElement.offsetHeight + "px");
addEventListener("resize", fit);
phone.addEventListener("change", place);

/** On a tablet a window takes the page while it runs: the buttons for the keys need the room. */
const fingers = () => matchMedia("(pointer:coarse)").matches && !phone.matches;

/** Before a program. */
export async function ready() {
  if (!view) await make();
  hide();
}
/** `tell(call, args)` gives the keys, the mouse... to the program that starts. */
export function connect(tell) { send = tell; }
export function happened(m) {
  if (m.open) {
    $("side").classList.add("playing");
    $("stage").hidden = $("enlarge").hidden = false;
    shape = m.open[1] / m.open[0];
    fit();
    place();
    enlarge(document.body.classList.contains("big") || fingers());
    view.open(...m.open);
  }
  if (m.show) view.show(...m.show);
  if (m.after) { last = m.after; view.after(); }
  if (m.hear) view.sound(), view.hear(m.hear);
  if (m.copy !== undefined) view.copy(m.copy);
  if (m.full !== undefined) view.full(m.full);
  if (m.close) hide();
}
/** The program is finished: its last image stays. */
export function stop() {
  send = () => {};
  view?.stop();
  if (fingers()) enlarge(false);
}
export function hide() {
  $("stage").hidden = $("enlarge").hidden = true;
  $("side").classList.remove("playing");
  document.body.classList.remove("big");
  place();
}

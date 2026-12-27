// Where a program with a window runs when the page is on the web. The day Colibri draws games in a
// page, it is `place` that starts them in `box`; until then it says how to run them for real.

import { el, t } from "./ui.js";

export function place(box) {
  box.append(el("div.stage", {},
    el("div.screen", { "aria-hidden": "true" }, el("i"), el("i"), el("i"), el("img", { src: "../icon.svg", alt: "", width: 84, height: 84 })),
    el("h3", {}, t("noWindow")), el("p", {}, t("noWindowHelp")), el("code", {}, "coli blocks"),
    el("a.button", { href: "https://github.com/sh4rk0000/colibri#start", target: "_blank", rel: "noopener" }, t("getColibri"))));
}

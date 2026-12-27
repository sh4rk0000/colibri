// The pages are written in English, and fr.txt (languages/fr.txt) has the French of what has `data-t`.
// And the look, at once: Blockibri keeps the same choice at the same place.
const LOOK = "blockibri look";
function setLook(name) { document.documentElement.dataset.look = name; }
try { setLook(localStorage.getItem(LOOK) === "light" ? "light" : "dark"); } catch { setLook("dark"); }
addEventListener("DOMContentLoaded", () => {
  document.getElementById("look-of-page").onclick = () => {
    setLook(document.documentElement.dataset.look === "light" ? "dark" : "light");
    try { localStorage.setItem(LOOK, document.documentElement.dataset.look); } catch {}
  };
});
let language = "en", words = {}; // English -> translation
const here = document.currentScript.src; // a page can be in a folder, fr.txt is next to this file
const t = s => words[s] ?? s;
async function translate(name) {
  words = {};
  if (name !== "en") {
    let key = "";
    try {
      for (const l of (await (await fetch(new URL(name + ".txt", here))).text()).split("\n")) l.startsWith("    ") ? words[key] = l.slice(4) : key = l;
    } catch { name = "en"; }
  }
  language = document.documentElement.lang = name;
  for (const e of document.querySelectorAll("[data-t]")) for (const what of e.dataset.t.split(" ")) {
    const first = "first-" + what, now = what === "text" ? e.textContent : e.getAttribute(what);
    if (!e.hasAttribute(first)) e.setAttribute(first, now);
    const s = t(e.getAttribute(first));
    what === "text" ? e.textContent = s : e.setAttribute(what, s);
  }
}
/** English, or what the person chose in the menu: never the language of the browser. */
function wanted() {
  try { return localStorage.getItem("language") === "fr" ? "fr" : "en"; } catch { return "en"; }
}

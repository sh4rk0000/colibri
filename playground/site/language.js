// The pages are written in English, and fr.txt (languages/fr.txt) has the French of what has `data-t`.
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
function wanted() {
  let list = [...navigator.languages || []];
  try { list.unshift(localStorage.getItem("language") || ""); } catch {}
  return list.map(l => l.slice(0, 2)).find(l => l === "en" || l === "fr") || "en";
}

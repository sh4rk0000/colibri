// The list of the packages, and a page for each one: packages/#table or packages/#user/project.
// The official ones are in official.json, the others come from GitHub, straight to this browser.
"use strict";

const $ = id => document.getElementById(id);
const API = "https://api.github.com", RAW = "https://raw.githubusercontent.com", SITE = "https://github.com";
const TOPIC = "colibri-package", OFFICIAL = "sh4rk0000/colibri";
const PLACE = /^[A-Za-z0-9_][\w.-]*\/[A-Za-z0-9_][\w.-]*$/;
const INCLUDED = ["json", "net", "web", "store", "game", "ui"]; // no package can have these names
const say = (text, values) => text.replace(/\{(\w+)\}/g, (_, k) => values[k]);

/** The name to import: `coli-table` and `colibri-table` are both `table`. The same as in src/packages.rs. */
const nameOf = place => place.split("/")[1].toLowerCase().replace(/(\.coli)+$/, "").replace(/(-coli)+$/, "").replace(/^(coli-)+/, "").replace(/^(colibri-)+/, "").replace(/[-.]/g, "_");

/** What we keep of a project of GitHub, or null when `coli add` could not take it. */
function project(x) {
  const place = x && typeof x.full_name === "string" ? x.full_name : "";
  if (!PLACE.test(place) || place.toLowerCase() === OFFICIAL) return null;
  const name = nameOf(place);
  if (!name || /^\d/.test(name) || INCLUDED.includes(name)) return null;
  const day = typeof x.pushed_at === "string" ? new Date(x.pushed_at) : NaN;
  return {
    place, name, about: clean(x.description, 160), stars: Number.isSafeInteger(x.stargazers_count) ? x.stargazers_count : 0,
    license: clean(x.license && x.license.spdx_id, 30), day: isNaN(day) ? null : day, old: x.archived === true,
  };
}

// ---------------------------------------------------------------- questions to GitHub

// GitHub answers 10 searches per minute to a visitor: the answers are kept for 10 minutes, and
// older ones still serve when there is nothing better.
const FRESH = 10 * 60e3, KEPT = 30;
const kept = {
  all() { try { return JSON.parse(localStorage.getItem("packages")) || {}; } catch { return {}; } },
  get(q) { const x = this.all()[q]; return x && typeof x.at === "number" ? x : null; },
  put(q, data) {
    const all = Object.entries({ ...this.all(), [q]: { at: Date.now(), data } }).sort((a, b) => b[1].at - a[1].at).slice(0, KEPT);
    try { localStorage.setItem("packages", JSON.stringify(Object.fromEntries(all))); } catch {}
  },
};
/** Why there is no answer, in words. */
class Problem extends Error {}

async function ask(path, keep) {
  const old = kept.get(path), age = old && Date.now() - old.at;
  if (old && age >= 0 && age < FRESH) return { data: old.data };
  try {
    let r;
    try { r = await fetch(`${API}/${path}`, { credentials: "omit" }); } catch { throw new Problem(t("I can't reach GitHub. Is this computer online?")); }
    if (r.status === 403 || r.status === 429) {
      const until = Number(r.headers.get("x-ratelimit-reset")) * 1000 || Date.now() + 60e3;
      throw new Problem(say(t("GitHub only answers a few questions per minute. It will answer again at {time}."), { time: new Date(until + 1000).toLocaleTimeString(language) }));
    }
    if (r.status === 404) return { data: null };
    const answer = r.ok && await r.json().catch(() => null);
    if (!answer) throw new Problem(say(t("GitHub has a problem ({number}). Try again later."), { number: r.status }));
    const data = keep(answer);
    kept.put(path, data);
    return { data };
  } catch (e) {
    if (old) return { data: old.data, problem: e.message };
    throw e;
  }
}
// only the parts that `project` reads are kept
const parts = x => x && { full_name: x.full_name, description: x.description, stargazers_count: x.stargazers_count, license: x.license && { spdx_id: x.license.spdx_id }, pushed_at: x.pushed_at, archived: x.archived };

async function search(words) {
  const q = encodeURIComponent(`${words} topic:${TOPIC} archived:false`.trim());
  const { data, problem } = await ask(`search/repositories?q=${q}&sort=stars&per_page=100`, x => ({ count: x && x.total_count, items: x && Array.isArray(x.items) ? x.items.map(parts) : [] }));
  const items = (Array.isArray(data && data.items) ? data.items : []).map(project).filter(Boolean);
  return { items, more: data && data.count > 100, problem };
}

/** The start of a file of a project, or null when it is not there. */
async function file(place, path, most = 200000) {
  let r;
  try { r = await fetch(`${RAW}/${place}/HEAD/${path.split("/").map(encodeURIComponent).join("/")}`, { credentials: "omit" }); } catch { throw new Problem(t("I can't reach GitHub. Is this computer online?")); }
  if (!r.ok) return null;
  const reader = r.body.getReader(), decoder = new TextDecoder();
  let text = "";
  for (;;) { // never more than what we show, even if the file is huge
    const { done, value } = await reader.read();
    text += decoder.decode(value, { stream: !done });
    if (done) return text;
    if (text.length > most) { reader.cancel().catch(() => {}); return text.slice(0, most) + "\n"; }
  }
}

// ---------------------------------------------------------------- pieces of page

function command(what, big) {
  const text = "coli add " + what;
  const button = el("button", { type: "button", "aria-label": `${t("Copy")}: ${text}`, onclick: async () => {
    try { await navigator.clipboard.writeText(text); button.textContent = t("Copied"); } catch { getSelection().selectAllChildren(button.previousSibling); }
    setTimeout(() => { button.textContent = t("Copy"); }, 1800);
  } }, t("Copy"));
  return el("div", { class: big ? "command big" : "command" }, el("code", null, text), button);
}
const stars = n => n === 1 ? t("1 star") : say(t("{n} stars"), { n: n.toLocaleString(language) });
const change = p => p.day ? say(t("last change {day}"), { day: p.day.toLocaleDateString(language, { dateStyle: "medium" }) }) : "";
const facts = all => all.filter(Boolean).join(" · ");
const out = (address, text) => el("a", { href: address, rel: "noopener noreferrer nofollow" }, text); // always an address that we made

function row(place, title, about, more, looks) {
  return el("li", null,
    el("div", null, el("h3", null, el("a", { href: "#" + place }, title)), about && el("p", null, about), more && el("p", { class: "soft" }, more), looks && el("p", { class: "look" }, looks)),
    command(place));
}

/** The official package that this name could be taken for. The same as in src/packages.rs. */
function looksOfficial(name) {
  const short = n => n.replace(/[\d_]+$/, "").replace(/s+$/, "").replace(/_/g, "");
  const near = (a, b) => {
    let k = 0;
    while (k < a.length && k < b.length && a[k] === b[k]) k++;
    const x = a.slice(k), y = b.slice(k);
    const swapped = x.length > 1 && x.length === y.length && x[0] === y[1] && x[1] === y[0] && x.slice(2) === y.slice(2);
    const one = (x && y && x.slice(1) === y.slice(1)) || (x && x.slice(1) === y) || (y && y.slice(1) === x);
    return k > 0 && (swapped || (one && k + Math.max(x.length, y.length) > 4));
  };
  const names = official.map(o => o.name);
  return names.find(n => n === name) || names.find(n => short(n) === short(name) || near(name, n));
}
const careful = name => { const n = looksOfficial(name); return n ? say(t("This is not the official package {name}."), { name: n }) : ""; };

// ---------------------------------------------------------------- the list

let official = []; // {name, text, about, words}
let all = null; // the packages of everybody: {items, more, problem}
let turn = 0, timer;
const wordsOf = s => s.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const fits = (words, text) => { const inside = wordsOf(text); return words.every(w => inside.some(x => x.startsWith(w))); };

function theirs(found, words, note) {
  $("others").replaceChildren(...found.items.map(p => row(p.place, p.place, p.about, facts([stars(p.stars), change(p)]), careful(p.name))));
  const problem = note || found.problem;
  const none = words.length ? t("No package of this kind yet.") : t("Nobody has published one yet. Yours could be the first!");
  $("state").replaceChildren(...[
    problem || (found.items.length ? found.more && !words.length ? t("These are the 100 with the most stars. Search to find the others.") : "" : none),
    problem && " ", problem && el("button", { type: "button", onclick: () => { all = null; list(); } }, t("Try again")),
  ].filter(Boolean));
}

async function list() {
  const mine = ++turn, words = wordsOf($("search").value);
  clearTimeout(timer);
  const ours = official.filter(o => fits(words, `${o.words} ${t(o.about)}`));
  $("official").replaceChildren(...ours.map(o => row(o.name, o.name, inline(t(o.about)))));
  $("ours").hidden = !ours.length;
  $("yours").hidden = words.length > 0;
  if (!all) $("state").textContent = t("Asking GitHub...");
  try {
    all = all || await search("");
    if (mine !== turn) return;
    // what is already here answers at once, GitHub only helps when it has more
    const here = { items: all.items.filter(p => fits(words, `${p.place} ${p.about}`)), more: all.more, problem: all.problem };
    theirs(here, words);
    if (!words.length || !all.more) return;
    timer = setTimeout(async () => {
      try { const found = await search(words.join(" ")); if (mine === turn) theirs(found, words); } catch (e) { if (mine === turn) theirs(here, words, e.message); }
    }, 700);
  } catch (e) {
    if (mine === turn) theirs({ items: [] }, words, e instanceof Problem ? e.message : t("This browser is too old for this page."));
  }
}

// ---------------------------------------------------------------- the page of a package

function functions(name, o) {
  const one = (before, f) => [el("dt", null, before, el("b", null, f.name), f.takes), el("dd", null, ...prose(f.note))];
  const thing = x => [
    el("dt", null, `${name}.`, el("b", null, x.name), "(...)"),
    el("dd", null, ...prose(x.note), x.fields.join("").trim() && el("pre", null, paint(x.fields.join("\n").trim())), x.funcs.length ? el("dl", null, ...x.funcs.flatMap(f => one(".", f))) : null),
  ];
  const told = o.funcs.filter(f => f.note), rest = o.funcs.filter(f => !f.note);
  if (!told.length && !rest.length && !o.things.length) return null;
  const others = rest.length ? el("dl", null, ...rest.flatMap(f => one(`${name}.`, f))) : null;
  const main = told.length || o.things.length ? el("dl", null, ...told.flatMap(f => one(`${name}.`, f)), ...o.things.flatMap(thing)) : null;
  return el("div", { class: "box" }, main, others && (main ? el("details", null, el("summary", null, t("The others, without explanation")), others) : others));
}

/** The program, and the other files that it uses, read when they are asked for. */
function source(place, folder, first, text, files) {
  const box = el("div"), tabs = el("div", { class: "files" }), seen = new Map([[first, text]]);
  const add = (from, names) => {
    for (const n of names) {
      const path = (from.includes("/") ? from.slice(0, from.lastIndexOf("/") + 1) : "") + n.replace(/^\.\//, "").replace(/\.coli$/, "") + ".coli";
      if (seen.size < 40 && /^[\w-][\w .-]*(\/[\w-][\w .-]*)*$/.test(path) && !seen.has(path)) seen.set(path, null);
    }
  };
  const show = async path => {
    if (seen.get(path) === null) {
      try { seen.set(path, visible(await file(place, folder + path) ?? t("(this file is not there)"))); } catch (e) { box.replaceChildren(tabs, el("p", null, e.message)); return; }
      add(path, outline(seen.get(path)).files);
    }
    const now = seen.get(path);
    tabs.replaceChildren(...(seen.size > 1 ? [...seen.keys()].map(p => el("button", { type: "button", "aria-pressed": String(p === path), onclick: () => show(p) }, p)) : []));
    box.replaceChildren(tabs, now.includes("\ufffd") ? el("p", { class: "warn" }, t("Careful: this file has hidden letters, shown as �. They can make a program look like another one.")) : "", el("pre", { class: "box", tabindex: "0" }, paint(now)));
  };
  add(first, files);
  show(first);
  return box;
}

async function one(place) {
  const mine = ++turn, ours = official.find(o => o.name === place), page = $("one");
  const back = el("p", null, el("a", { href: "#" }, t("All the packages")));
  page.replaceChildren(back, el("p", { role: "status" }, t("Asking GitHub...")));
  let name = place, text, readme = null, info = null, problem = "";
  if (!ours) {
    name = nameOf(place);
    try {
      const known = Object.values(kept.all()).flatMap(x => x.data && Array.isArray(x.data.items) ? x.data.items : []).find(x => x && x.full_name === place);
      const details = known ? Promise.resolve({ data: known }) : ask(`repos/${place}`, parts).catch(e => { problem = e.message; return { data: null }; });
      [text, readme, info] = await Promise.all([file(place, name + ".coli"), file(place, "README.md", 60000), details.then(d => project(d.data))]);
    } catch (e) { problem = e.message; }
  } else text = ours.text;
  if (mine !== turn) return;
  const github = ours ? `${SITE}/${OFFICIAL}/tree/main/packages/${name}` : `${SITE}/${place}`;
  const title = el("h2", null, name);
  if (typeof text !== "string") {
    page.replaceChildren(back, title, el("p", null, problem || say(t("{place} is not a Colibri package, or it is private: there is no file {name}.coli in it."), { place, name })), el("p", null, out(github, t("See it on GitHub"))));
    return;
  }
  text = visible(text);
  const o = outline(text), looks = ours ? "" : careful(name);
  const license = !info ? "" : !info.license ? t("no license") : info.license === "NOASSERTION" ? t("its own license") : say(t("license {name}"), { name: info.license });
  const lines = say(t("{n} lines to read"), { n: text.split("\n").length - 1 });
  page.replaceChildren(...[
    back, title, el("p", { class: "lead" }, ours ? inline(t(o.about)) : info && info.about || clean(o.about, 160)),
    command(place, true),
    el("p", { class: "soft" }, facts(ours ? [t("Official package"), say(t("license {name}"), { name: "MIT" }), lines] : [say(t("made by {user}"), { user: place.split("/")[0] }), info && stars(info.stars), license, info && change(info), lines])),
    problem && el("p", { class: "soft" }, problem),
    info && info.old && el("p", { class: "warn" }, t("Its author has stopped working on it.")),
    !ours && el("p", { class: "warn" }, el("strong", null, looks ? looks + " " : ""), t("Anybody can publish a package, and nobody checked this one. It can do all that your programs can, like read and delete your files: read it before you use it.")),
    o.top && el("h2", null, t("How to use it")), o.top && el("pre", { class: "box words" }, o.top),
    ...(f => f ? [el("h2", null, t("What is inside")), f] : [])(functions(name, o)),
    readme && el("h2", null, "README"), readme && markdown(visible(readme)),
    el("h2", null, t("The program")), source(ours ? OFFICIAL : place, ours ? `packages/${name}/` : "", name + ".coli", text, o.files),
    el("p", null, out(github, t("All its files on GitHub"))),
  ].filter(Boolean));
}

// ---------------------------------------------------------------- where we are

function show() {
  const place = location.hash.slice(1), single = official.some(o => o.name === place) || PLACE.test(place);
  $("list").hidden = single;
  $("one").hidden = !single;
  document.title = single ? `${place} - ${t("Colibri packages")}` : t("Colibri packages");
  single ? one(place) : list();
}
$("search").oninput = list;
onhashchange = () => { show(); scrollTo(0, 0); if (!$("one").hidden) $("one").focus({ preventScroll: true }); };
$("language").onchange = async e => {
  try { localStorage.setItem("language", e.target.value); } catch {}
  await translate(e.target.value);
  show();
};
(async () => {
  await translate(wanted());
  $("language").value = language;
  try {
    official = (await (await fetch("official.json")).json()).map(o => ({ ...o, about: outline(o.text).about, words: `${o.name} ${o.text.split("\n").filter(l => /^\s*(#|func )/.test(l)).join(" ")}` }));
  } catch {}
  show();
})();

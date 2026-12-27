// Reads programs and README files written by strangers, and makes safe pieces of page from them.
"use strict";

/** The only way things go in the page: texts stay texts, whatever is written in them. */
function el(tag, more, ...inside) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(more || {})) k === "class" ? e.className = v : k === "onclick" ? e.onclick = v : e.setAttribute(k, v);
  e.append(...inside.filter(x => x || x === 0));
  return e;
}

// Letters that show nothing, or that turn the others around: a program could look like another one.
const HIDDEN = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u061c\u200b\u200e\u200f\u2028-\u202e\u2060-\u206f\ufeff\ufff9-\ufffb]|\u{e0001}|[\u{e0020}-\u{e007f}]/gu;
/** One short line. */
function clean(x, most) {
  const s = (typeof x === "string" ? x : "").replace(/[\n\r\t]/g, " ").replace(HIDDEN, " ").replace(/\s+/g, " ").trim(), letters = [...s];
  return letters.length > most ? letters.slice(0, most - 3).join("").trim() + "..." : s;
}
/** A whole file, with a mark where something was hidden. */
const visible = x => x.replace(/^\ufeff/, "").replace(/\r\n?/g, "\n").replace(HIDDEN, "\ufffd");

// ---------------------------------------------------------------- programs

const WORDS = new Set("if else elif while repeat for in func thing return break continue and or not true false global self try catch to step import use as parallel".split(" "));

/** What each letter of a program is: "c" code, "s" text, "#" comment. */
function kinds(text) {
  const out = new Array(text.length);
  const stack = [{}]; // where we are: code, or a text and its quote
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "\n") while (stack.length > 1 && !stack[stack.length - 1].long) stack.pop();
    const here = stack[stack.length - 1];
    if (here.quote) {
      out[i] = "s";
      if (c === "\\" && i + 1 < text.length && text[i + 1] !== "\n") out[++i] = "s";
      else if (c === "{") stack.push({ braces: 0, long: here.long });
      else if (c === here.quote && !here.long) stack.pop();
      else if (c === here.quote && text.startsWith(c.repeat(3), i)) { out[++i] = out[++i] = "s"; stack.pop(); }
      continue;
    }
    const inText = stack.length > 1;
    out[i] = inText ? "s" : "c";
    if (c === '"' || c === "'") {
      const long = text.startsWith(c.repeat(3), i);
      stack.push({ quote: c, long });
      out[i] = "s";
      if (long) out[++i] = out[++i] = "s";
    } else if (c === "#" && !inText) {
      for (; i < text.length && text[i] !== "\n"; i++) out[i] = "#";
      i--;
    } else if (inText && c === "{") here.braces++;
    else if (inText && c === "}" && here.braces-- === 0) stack.pop();
  }
  return out;
}

/** A program with its colors. */
function paint(text) {
  const all = document.createDocumentFragment();
  if (text.length > 100000) { all.append(text); return all; } // too many pieces for a slow computer
  const kind = kinds(text);
  for (let i = 0; i < text.length;) {
    let end = i + 1;
    while (end < text.length && kind[end] === kind[i]) end++;
    const part = text.slice(i, end);
    if (kind[i] !== "c") all.append(el("span", { class: kind[i] === "#" ? "c" : "s" }, part));
    else {
      let from = 0;
      for (const m of part.matchAll(/[\p{L}_][\p{L}\p{N}_]*|\d[\d._]*/gu)) {
        const c = /\d/.test(m[0][0]) ? "n" : WORDS.has(m[0]) ? "k" : part[m.index + m[0].length] === "(" ? "f" : "";
        if (!c) continue;
        all.append(part.slice(from, m.index), el("span", { class: c }, m[0]));
        from = m.index + m[0].length;
      }
      all.append(part.slice(from));
    }
    i = end;
  }
  return all;
}

/** A comment: its lines follow each other, except those that are moved to the right. */
function prose(text) {
  return text.replace(/\n(?=\S)/g, " ").split(/`([^`\n]+)`/).map((x, i) => i % 2 ? el("code", null, x) : x);
}
/** Without the empty lines around it, and the spaces that all the lines have in front. */
function flat(text) {
  const lines = text.replace(/^\s*\n/, "").trimEnd().split("\n");
  const most = Math.min(...lines.filter(l => l.trim()).map(l => l.search(/\S/)));
  return lines.map(l => l.slice(most)).join("\n");
}

/** What is in a program: the comment at the top, its functions and things with the comments above
 *  them, and the other files that it uses. */
function outline(text) {
  const kind = kinds(text), out = { about: "", top: "", funcs: [], things: [], files: [] };
  const note = l => l.replace(/^\s*# ?/, "");
  let at = 0, notes = [], thing = null, start = true;
  for (const line of text.split("\n")) {
    const from = at, first = line.search(/\S/), k = kind[from + Math.max(first, 0)];
    at += line.length + 1;
    if (first >= 0 && k === "#") { notes.push(note(line)); continue; }
    if (start) { out.about = notes[0] || ""; out.top = flat(notes.slice(1).join("\n")); start = false; if (first < 0) notes = []; }
    if (first < 0) { notes = []; continue; }
    if (k !== "c") { notes = []; continue; } // inside a long text
    if (first === 0) thing = null;
    const head = /^\s*(func|thing)\s+([\p{L}_][\p{L}\p{N}_]*)/u.exec(line);
    if (head && head[1] === "thing" && first === 0) {
      thing = { name: head[2], note: notes.join("\n"), fields: [], funcs: [] };
      out.things.push(thing);
    } else if (head && head[1] === "func" && (first === 0 || thing)) {
      // up to the last ), without the comments
      let takes = "", depth = 0;
      for (let i = from + head[0].length; i < text.length && takes.length < 1000; i++) {
        if (kind[i] === "#") continue;
        if (kind[i] === "c" && text[i] === "(") depth++;
        takes += text[i];
        if (kind[i] === "c" && text[i] === ")" && --depth === 0) break;
        if (depth === 0) break;
      }
      (first === 0 ? out.funcs : thing.funcs).push({ name: head[2], takes: takes[0] === "(" ? takes.replace(/\s*\n\s*/g, " ") : "()", note: notes.join("\n") });
    } else if (thing && !thing.funcs.length) thing.fields.push(line.replace(/^( {4}|\t)/, ""));
    const file = first === 0 && /^(?:use|import)\s+["']([^"'{}\\]+)["']/.exec(line);
    if (file) out.files.push(file[1]);
    notes = [];
  }
  return out;
}

// ---------------------------------------------------------------- README files

/** Bold, code and links of one paragraph. The addresses are only shown: nobody goes there by accident. */
function inline(text) {
  const all = document.createDocumentFragment();
  const s = text.slice(0, 5000).replace(/\[!\[[^\]]*\]\([^)]*\)\]\([^)]*\)/g, ""); // small pictures that are links: "build passing"
  let from = 0;
  const plain = x => x.replace(/&(lt|gt|amp|quot|nbsp);/g, (_, n) => ({ lt: "<", gt: ">", amp: "&", quot: '"', nbsp: " " })[n]);
  for (const m of s.matchAll(/`([^`]+)`|!\[([^\]]*)\]\([^)]*\)|\[([^\]]*)\]\(\s*([^)\s]*)[^)]*\)|\*\*([^*]+)\*\*|\*([^*\s][^*]*)\*|<\/?[a-zA-Z][^<>]*>/g)) {
    all.append(plain(s.slice(from, m.index)));
    from = m.index + m[0].length;
    if (m[1]) all.append(el("code", null, m[1]));
    else if (m[2]) all.append(el("small", null, `[${m[2]}]`));
    else if (m[3] !== undefined) all.append(plain(m[3]), /^https?:/i.test(m[4]) ? el("small", null, ` (${m[4]})`) : "");
    else if (m[5]) all.append(el("strong", null, plain(m[5])));
    else if (m[6]) all.append(el("em", null, plain(m[6])));
  }
  all.append(plain(s.slice(from)), text.length > 5000 ? "..." : "");
  return all;
}

/** The usual parts of Markdown. The rest is shown as it is written. */
function markdown(text) {
  const box = el("div", { class: "box readme" });
  let lines = [], open = ""; // the paragraph, the list or the quote that is not finished
  const close = () => {
    if (open === "p" || open === "blockquote") { const p = el(open, null, inline(lines.join(" "))); if (p.textContent.trim()) box.append(p); }
    else if (open === "table") box.append(el("pre", null, lines.join("\n")));
    else if (open) box.append(el(open, null, ...lines.map(l => el("li", null, inline(l)))));
    lines = []; open = "";
  };
  const add = (kind, l) => { if (open !== kind) close(); open = kind; lines.push(l); };
  let fence = null;
  for (const line of text.slice(0, 60000).replace(/<!--[^]*?(-->|$)/g, "").split("\n")) {
    const l = line.trim().slice(0, 5000);
    let m;
    if (fence) {
      if (l.startsWith("```")) { box.append(el("pre", null, fence.coli ? paint(fence.lines.join("\n")) : fence.lines.join("\n"))); fence = null; }
      else fence.lines.push(line);
    } else if (l.startsWith("```")) { close(); fence = { lines: [], coli: /^```\s*(coli|colibri|python)/i.test(l) }; }
    else if (!l) close();
    else if ((m = /^(#{1,6})\s+(.*?)#*$/.exec(l))) { close(); box.append(el(m[1].length < 3 ? "h3" : "h4", null, inline(m[2]))); }
    else if (/^([-*_])(\s*\1){2,}$/.test(l)) { close(); box.append(el("hr")); }
    else if ((m = /^[-*+]\s+(.*)/.exec(l))) add("ul", m[1]);
    else if ((m = /^\d{1,4}[.)]\s+(.*)/.exec(l))) add("ol", m[1]);
    else if (l.startsWith("|")) add("table", l);
    else if (l.startsWith(">")) add("blockquote", l.slice(1).trim());
    else if ((open === "ul" || open === "ol") && /^\s/.test(line)) lines[lines.length - 1] += " " + l;
    else add("p", l);
  }
  if (fence) box.append(el("pre", null, fence.lines.join("\n")));
  close();
  return box;
}

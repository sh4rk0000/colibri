// Reads a .coli text just enough to know what is in it: its functions, things, variables and
// imports. It never complains: mistakes are the work of `coli check`.
"use strict";

const path = require("path");

const NAME = "[\\p{L}_][\\p{L}\\p{N}_]*";
const HEADER = new RegExp(`^(func|thing)\\s+(${NAME})`, "u");

/** What each letter is: "c" code, "i" code inside a text ("{like this}"), "t" text, "#" comment. */
function kinds(text) {
  const out = new Array(text.length);
  const stack = [{}]; // where we are: code, or a text and its quote
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    let here = stack[stack.length - 1];
    if (c === "\n") {
      // only a long text goes on after the end of the line
      while (stack.length > 1 && !here.long) {
        stack.pop();
        here = stack[stack.length - 1];
      }
    }
    if (here.quote) {
      out[i] = "t";
      if (c === "\\" && i + 1 < text.length && text[i + 1] !== "\n") {
        out[++i] = "t";
      } else if (c === "{") {
        stack.push({ braces: 0 });
      } else if (c === here.quote && !here.long) {
        stack.pop();
      } else if (c === here.quote && text.startsWith(c.repeat(3), i)) {
        out[++i] = "t";
        out[++i] = "t";
        stack.pop();
      }
      continue;
    }
    out[i] = stack.length > 1 ? "i" : "c";
    if (c === '"' || c === "'") {
      const long = text.startsWith(c.repeat(3), i);
      stack.push({ quote: c, long });
      out[i] = "t";
      if (long) out[++i] = out[++i] = "t";
    } else if (c === "#") {
      for (; i < text.length && text[i] !== "\n"; i++) out[i] = "#";
      i--;
    } else if (stack.length > 1 && c === "{") {
      here.braces++;
    } else if (stack.length > 1 && c === "}" && here.braces-- === 0) {
      stack.pop();
      out[i] = "t";
    }
  }
  return out;
}

/** The text with spaces instead of the texts and comments, so that only code is left. */
function onlyCode(text, what = kinds(text)) {
  let out = "";
  for (let i = 0; i < text.length; i++) out += what[i] === "c" || text[i] === "\n" ? text[i] : " ";
  return out;
}

function width(line) {
  let n = 0;
  for (const c of line) {
    if (c === " ") n++;
    else if (c === "\t") n = (Math.floor(n / 4) + 1) * 4;
    else break;
  }
  return n;
}

/**
 * { imports: [{ name, alias, line }], uses: [{ name, line }], functions, things, variables }
 * A function: { name, use: "hit(damage)", what: "the comment above", line, end }
 * A thing: { name, use, what, line, end, functions, fields }
 * A variable or field: { name, use, value: "[1, 2]", line, inside: its function or null }
 */
function outline(text) {
  const what = kinds(text);
  const raw = text.split(/\r?\n/);
  const code = onlyCode(text, what).split(/\r?\n/);
  let start = 0; // of the line
  const out = { imports: [], uses: [], functions: [], things: [], variables: [] };
  let thing = null;
  let func = null;
  let depth = 0; // brackets that are still open
  const add = (list, item) => list.some((x) => x.name === item.name && x.inside === item.inside) || list.push(item);
  const variable = (name, value, line) => add(out.variables, { name, use: name, value, line, inside: func, thing });

  code.forEach((full, line) => {
    const comment = what.indexOf("#", start) - start;
    const note = comment >= 0 && comment < raw[line].length ? raw[line].slice(comment) : "";
    const real = raw[line].slice(0, raw[line].length - note.length).trimEnd(); // without the comment
    start = text.indexOf("\n", start) + 1;
    const continued = depth > 0;
    for (const c of full) {
      if ("([{".includes(c)) depth++;
      else if (")]}".includes(c) && depth > 0) depth--;
    }
    const s = full.trim();
    if (continued || !s) return;
    const indent = width(full);
    if (func && indent <= func.indent) func = null;
    if (thing && indent <= thing.indent) thing = null;
    for (const open of [func, thing]) if (open) open.end = line;

    const head = HEADER.exec(s);
    if (head) {
      depth = 0; // while typing, a bracket that is not closed yet must not hide the rest
      const place = full.indexOf(head[2], full.indexOf(head[1]) + head[1].length);
      const item = { name: head[2], what: commentAbove(raw, line), line, end: line, indent, inside: null };
      if (head[1] === "thing") {
        thing = Object.assign(item, { use: head[2], functions: [], fields: [] });
        func = null;
        add(out.things, thing);
        return;
      }
      const close = closing(full, place + head[2].length);
      item.use = real.slice(place, close < 0 ? undefined : close + 1);
      func = item;
      if (thing && indent > thing.indent) add(thing.functions, item);
      else add(out.functions, item);
      if (close >= 0) {
        for (const p of split(full.slice(place + head[2].length + 1, close))) {
          const name = p.split("=")[0].trim();
          if (new RegExp(`^${NAME}$`, "u").test(name)) variable(name, "", line);
        }
      }
      return;
    }
    let m;
    if ((m = /^use\s+(["'])(.+?)\1/.exec(real.trim())) && indent === 0) {
      out.uses.push({ name: m[2], line });
    } else if ((m = new RegExp(`^import\\s+(?:(${NAME})|(["'])(.+?)\\2)(?:\\s+as\\s+(${NAME}))?`, "u").exec(real.trim())) && indent === 0) {
      const name = (m[1] || m[3]).replace(/\.coli$/, "");
      out.imports.push({ name, alias: m[4] || name.split(/[/\\]/).pop(), line });
    } else if ((m = new RegExp(`^for\\s+(${NAME})(?:\\s*,\\s*(${NAME}))?`, "u").exec(s))) {
      for (const name of [m[1], m[2]]) if (name) variable(name, "", line);
    } else if ((m = new RegExp(`^catch\\s+(${NAME})`, "u").exec(s))) {
      variable(m[1], '""', line);
    } else if ((m = new RegExp(`^(${NAME}(?:\\s*,\\s*${NAME})*)\\s*=(?!=)`, "u").exec(s))) {
      const names = m[1].split(",").map((n) => n.trim());
      const at = full.indexOf("=") + 1;
      const value = names.length > 1 ? "" : real.slice(at).trim();
      for (const name of names) {
        if (thing && !func) add(thing.fields, { name, use: name, value, line, what: note.replace(/^#+\s*/, "").trim() });
        else variable(name, value, line);
      }
    }
  });
  return out;
}

function commentAbove(raw, line) {
  const found = [];
  for (let i = line - 1; i >= 0 && /^\s*#/.test(raw[i]); i--) found.unshift(raw[i].replace(/^\s*#+\s?/, "").trim());
  return found.join(" ").trim();
}
/** The place of the bracket that closes the first one after `from`, or -1. */
function closing(code, from) {
  let depth = 0;
  for (let i = from; i < code.length; i++) {
    if ("([{".includes(code[i])) depth++;
    else if (")]}".includes(code[i]) && --depth <= 0) return i;
  }
  return -1;
}
/** Cuts at the commas that are not inside brackets. */
function split(code) {
  const parts = [""];
  let depth = 0;
  for (const c of code) {
    if ("([{".includes(c)) depth++;
    if (")]}".includes(c)) depth--;
    if (c === "," && depth === 0) parts.push("");
    else parts[parts.length - 1] += c;
  }
  return parts;
}

/**
 * Where an `else`, `elif` or `catch` belongs: the spaces to put in front of it, or null when it is
 * already lined up with an `if` or a `try`, or when there is none above. In a `match`, an `else` is
 * lined up with the values.
 */
function lineUp(text, line, word) {
  const lines = onlyCode(text).split(/\r?\n/);
  const head = word === "catch" ? /^try\b/ : /^(if|elif|else\s+if)\b/;
  const now = width(lines[line]);
  let level = Infinity;
  let best = null;
  let inside = null; // the line one level deeper
  for (let i = line - 1; i >= 0 && level > 0; i--) {
    if (!lines[i].trim() || width(lines[i]) >= level) continue;
    if (word === "else" && inside !== null && /^match\s+[^\s=.]/.test(lines[i].trim())) {
      if (level === now) return null;
      if (best === null) best = /^\s*/.exec(lines[inside])[0];
    }
    inside = i;
    level = width(lines[i]);
    if (!head.test(lines[i].trim())) continue;
    if (level === now) return null;
    if (best === null) best = /^\s*/.exec(lines[i])[0];
  }
  return best;
}

/** The file of `use "name"`, like the compiler. */
function usedFile(from, name) {
  const file = path.resolve(path.dirname(from), name);
  return path.extname(file) ? file : `${file}.coli`;
}

/** The files where `import name` can be: next to this one, then in `packages`, here or higher. */
function importedFiles(from, name) {
  const files = [path.resolve(path.dirname(from), `${name}.coli`)];
  const inside = path.join("packages", name, `${path.basename(name)}.coli`);
  for (let dir = path.dirname(from); ; dir = path.dirname(dir)) {
    files.push(path.join(dir, inside));
    if (dir === path.dirname(dir)) return files;
  }
}

module.exports = { NAME, kinds, onlyCode, outline, lineUp, usedFile, importedFiles };

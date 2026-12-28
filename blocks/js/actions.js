// What can be done to a program, with the mouse, a finger or the keyboard.

import { gives, isLine, takes } from "./catalog.js";
import { fits } from "./draw.js";
import * as M from "./model.js";

/** Can this block be a line of that one? */
export function belongs(n, owner) {
  if (n.kind === "note") return true;
  if (owner.kind === "thing") return n.kind === "has" || n.kind === "func";
  if (n.kind === "has") return false;
  return owner.kind === "program" || !["func", "thing", "import", "use"].includes(n.kind);
}
const VALUES = new Set(["number", "text", "bool", "name", "self", "join", "list", "map", "minus", "not", "op", "chain", "to", "dot", "at", "pick", "each", "parallel", "invoke"]);
/** A block with round ends: it goes in the place of a value. */
export const isValueBlock = (n, root) => {
  if (VALUES.has(n.kind)) return true;
  if (n.kind !== "call" && n.kind !== "method") return false;
  if (isLine(n)) return false;
  const all = M.names(root), its = n.kind === "call" ? all.functions.get(n.text) : [...all.things.values()].flatMap(x => x.functions).find(f => f.name === n.text);
  return its ? its.value : true;
};
/** A value that lands where a line goes becomes one: "show" it, or "if" it. */
export function asLine(n) {
  if (!VALUES.has(n.kind) && !["call", "method"].includes(n.kind)) return n;
  if (n.kind === "method" && ["pop"].includes(n.text)) return n;
  return gives(n) === "yes" ? M.make("if", undefined, [n]) : M.make("call", "print", [n]);
}

/** Puts lines in a block. Returns the new tree. What they need (a module, a first value, an open
 *  window) comes with them, so that they work at once. */
export function addLines(root, nodes, { of = 0, before = 0 }, kit) {
  let owner = M.place(root, of)?.node ?? root;
  const { imports, starts } = M.prepare(root, nodes, kit);
  const at = () => { const i = before ? (M.place(root, of).node.body ?? []).findIndex(n => n.id === before) : -1; return i < 0 ? (M.place(root, of).node.body ?? []).length : i; };
  // a drawing needs a window, and a loop that draws it again and again
  for (const [module, inside] of [["game", ["clear", "rect", "circle", "line", "text", "image", "full_screen"]], ["ui", ["title", "label", "button", "field", "check", "slider", "columns", "line", "space", "menu", "list", "look"]]]) {
    let opened = false, uses = false;
    const its = (x, names) => x.kind === "method" && x.args[0].kind === "name" && x.args[0].text === module && names.includes(x.text);
    M.each(root, x => { opened ||= its(x, ["open"]); });
    nodes.forEach(n => M.each(n, x => { uses ||= its(x, inside); opened ||= its(x, ["open"]); }));
    if (opened || !uses || owner.kind === "func") continue;
    const window = kit.lines(module === "game" ? "game.open(\"My game\", 800, 600)\nwhile game.running()\n    game.clear(\"black\")" : "ui.open(\"My window\", 360, 420)\nwhile ui.running()");
    const loop = window.at(-1);
    window[window.length - 1] = { ...loop, body: [...loop.body ?? [], ...nodes].filter((n, i, all) => i > 0 || all.length < 2 || !its(n, ["clear"]) || !its(all[1], ["clear"])) };
    nodes = window;
    if (owner !== root) { of = 0; before = 0; owner = root; }
  }
  root = M.insert(root, of, "body", at(), nodes);
  const first = M.top(root);
  if (starts.length) root = M.insert(root, 0, "body", first, starts);
  if (imports.length) root = M.insert(root, 0, "body", M.top(root) === 0 ? 0 : first, imports);
  return root;
}
/** Puts a value in a place. What was there goes inside the new one if it can. */
export function addValue(root, node, id, { append = false, at = Infinity, wrap = false } = {}, kit) {
  const p = M.place(root, id), old = p.node;
  const need = M.prepare(root, [node], kit);
  if (append) {
    const parts = old.kind === "join" ? old.args : old.text ? [M.make("part", old.text)] : [];
    root = M.change(root, id, () => ({ ...M.make("join", undefined, [...parts.slice(0, at), node, ...parts.slice(at)]), id: old.id, ...old.long && { long: true } }));
  } else {
    const plain = ["number", "text", "bool"].includes(old.kind);
    if (wrap && node.args && !plain) {
      const i = node.args.findIndex((a, i) => ["number", "text", "bool", "name"].includes(a.kind) && fits(old, takes(node, i)));
      if (i >= 0) node = { ...node, args: node.args.map((a, k) => k === i ? old : a) };
    }
    root = M.change(root, id, () => node);
  }
  if (need.starts.length) root = M.insert(root, 0, "body", M.top(root), need.starts);
  if (need.imports.length) root = M.insert(root, 0, "body", 0, need.imports);
  return root;
}

/** Moves a line up or down by one place, going in and out of the blocks around it. */
export function step(root, id, down) {
  const p = M.place(root, id);
  if (!p || p.key !== "body") return root;
  const without = M.remove(root, id), list = p.parent.body, next = list[p.index + (down ? 1 : -1)];
  const into = (owner, key) => belongs(p.node, owner) && key;
  if (next) {
    const doors = [next, ...next.next ?? []].filter(x => ["if", "elif", "else", "while", "repeat", "for", "func", "thing", "try", "catch", "case"].includes(x.kind)), door = down ? doors[0] : doors.at(-1);
    if (door && into(door, true)) return M.insert(without, door.id, "body", down ? 0 : (door.body ?? []).length, [p.node]);
    return M.insert(without, p.parent.id, "body", p.index + (down ? 1 : -1), [p.node]);
  }
  return leave(root, id, down);
}
/** Out of the block around it. */
export function leave(root, id, down) {
  const p = M.place(root, id);
  if (!p?.parent || p.parent.id === 0) return root;
  let out = M.place(root, p.parent.id);
  const without = M.remove(root, id);
  // from `else` to the lines of `if`, and back
  const parts = (out.key === "next" ? [out.parent, ...out.parent.next] : [out.node, ...out.node.next ?? []]).filter(x => x.kind !== "match"); // no line is right under it
  const other = parts[parts.findIndex(x => x.id === out.node.id) + (down ? 1 : -1)];
  if (other) return M.insert(without, other.id, "body", down ? 0 : (other.body ?? []).length, [p.node]);
  if (out.key === "next") out = M.place(root, out.parent.id);
  if (!belongs(p.node, out.parent)) return root;
  return M.insert(without, out.parent.id, "body", out.index + (down ? 1 : 0), [p.node]);
}
/** Into the block just above. */
export function enter(root, id) {
  const p = M.place(root, id), above = p?.key === "body" && p.parent.body[p.index - 1];
  return above && ["if", "while", "repeat", "for", "func", "thing", "try", "match"].includes(above.kind) ? step(root, id, false) : root;
}

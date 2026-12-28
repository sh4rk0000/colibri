// Everything with the keyboard. The program is one stop for Tab: inside, the arrows move from block
// to block, and into their values.

import { enter, leave, step } from "./actions.js";
import { dragging } from "./drag.js";
import { blockMenu, click, isTyping } from "./edit.js";
import * as M from "./model.js";
import { $, popupIsOpen, t } from "./ui.js";

export function listen(app) {
  const canvas = $("canvas"), store = app.store;
  /** Blocks and values, in the order of the program. */
  const all = lines => {
    const out = [];
    M.each(store.root, n => { if (n.id && n.kind !== "part" && (!lines || M.place(store.root, n.id).key !== "args")) out.push(n.id); });
    return out;
  };
  const go = (by, lines) => {
    const list = all(lines), now = lines && store.selected ? M.lineOf(store.root, store.selected)?.id : store.selected, at = list.indexOf(now);
    const to = at < 0 ? (by > 0 ? 0 : list.length - 1) : Math.max(0, Math.min(list.length - 1, at + by));
    app.select(list[to] ?? 0, true);
  };
  const line = () => M.lineOf(store.root, store.selected)?.id;
  const moved = root => { if (root !== store.root) { store.commit(root); app.say(t("moved")); } };

  canvas.addEventListener("keydown", e => {
    if (dragging() || isTyping() || e.target !== canvas) return;
    const id = store.selected, simple = !e.ctrlKey && !e.metaKey && !e.altKey;
    const does = {
      ArrowDown: () => e.altKey ? id && moved(step(store.root, line(), true)) : go(1, true),
      ArrowUp: () => e.altKey ? id && moved(step(store.root, line(), false)) : go(-1, true),
      ArrowRight: () => e.altKey ? id && moved(enter(store.root, line())) : go(1, false),
      ArrowLeft: () => e.altKey ? id && moved(leave(store.root, line(), true)) : go(-1, false),
      Home: () => app.select(all(true)[0], true), End: () => app.select(all(true).at(-1), true),
      Enter: () => simple && id && open(id), " ": () => simple && id && open(id),
      Delete: () => id && app.throwAway([id]), Backspace: () => id && app.throwAway([id]),
      Escape: () => app.select(0),
      m: () => simple && id && blockMenu(id), ContextMenu: () => id && blockMenu(id),
      "/": () => app.search(),
      "+": () => simple && document.getElementById("b" + id)?.querySelector(":scope > .row .plus, :scope > .plus, :scope > .foot .plus")?.click(),
    }[e.key];
    if (!does) return;
    e.preventDefault();
    does();
  });
  /** Enter: what is written in the block, or its first place. */
  function open(id) {
    const e = document.getElementById("b" + id);
    if (e?.dataset.act) return click(e);
    const first = e?.querySelector("[data-act]:not(.plus)");
    first ? click(first) : blockMenu(id);
  }

  addEventListener("keydown", e => {
    const ctrl = e.ctrlKey || e.metaKey, key = e.key.toLowerCase(), writing = e.target.closest?.("input,textarea");
    if (ctrl && e.key === "Enter") { e.preventDefault(); return app.result.going ? app.stop() : app.run(); }
    if (ctrl && key === "s") { e.preventDefault(); return app.save(); }
    if (writing || $("gallery").open || popupIsOpen() || dragging()) return;
    const does = ctrl && !e.altKey ? { z: () => e.shiftKey ? store.redo() : store.undo(), y: () => store.redo(), d: () => app.act.duplicate(store.selected), c: () => getSelection().isCollapsed && app.act.copy(store.selected), x: () => app.act.cut(store.selected), v: () => app.act.paste(store.selected), "=": () => app.zoom(1), "+": () => app.zoom(1), "-": () => app.zoom(-1), 0: () => app.zoom(0) }[key]
      : e.key === "/" && !e.altKey ? () => app.search() : null;
    if (!does) return;
    if (key !== "c" || getSelection().isCollapsed) e.preventDefault();
    does();
  });
}

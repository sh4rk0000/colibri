// Colibri itself. On the web it is the wasm module of the folder above; with `coli blocks` it is
// the real compiler, behind the small server of src/blocks.rs. Both have the same functions:
//   read(text) -> { tree } or { mistake }      write(tree) -> { text, lines }
//   check(text, name) -> {} or { mistake }     run(text, options) -> { type(text), stop() }
//   steps(what, name) -> some steps of a program, see steps.js and src/trace.rs

import { t } from "./ui.js";

export const onComputer = document.documentElement.dataset.place === "computer";

/** The JSON of a tree, without what only the page needs. */
const letters = list => JSON.stringify(list);

// ---- on the web

async function web() {
  const text = new TextDecoder(), bytes = new TextEncoder();
  const module = await WebAssembly.compileStreaming(fetch("../colibri.wasm"));
  // here it only reads and writes programs: what a running program needs from the page is not there
  const page = Object.fromEntries(WebAssembly.Module.imports(module).map(i => [i.name, () => 0]));
  const start = async () => (await WebAssembly.instantiate(module, { page })).exports;
  let wasm = null, language = "en";
  const memory = () => new Uint8Array(wasm.memory.buffer);
  const give = s => { const b = bytes.encode(s), p = wasm.room(b.length); memory().set(b, p); };
  async function ask(what, s) {
    if (!wasm) { wasm = await start(); give(language); wasm.speak(); }
    try {
      give(s);
      const n = wasm.blocks(what), p = wasm.answer();
      return JSON.parse(text.decode(memory().subarray(p, p + n)));
    } catch (e) {
      wasm = null; // after a crash its memory can't be trusted
      return { crashed: true, mistake: { line: 0, message: String(e), hint: "", file: "" } };
    }
  }
  return {
    read: s => ask(0, s), write: tree => ask(1, letters(tree)), check: s => ask(2, s), steps: s => ask(3, s),
    speak(l) { language = l; wasm = null; }, // the module keeps its first language
    run: (code, on) => play(code, language, on),
  };
}

/** Runs in a worker, like the page to try Colibri: after each answer the program starts again, and
 *  what was already shown is skipped. */
function play(code, language, on) {
  const answers = [], seed = Math.random();
  let seen = 0, skip = 0, worker = new Worker("../worker.js");
  const go = () => { skip = seen; worker.postMessage({ code, answers, seed, language, dots: Math.min(devicePixelRatio || 1, 2) }); };
  worker.onmessage = ({ data }) => {
    if (data.out !== undefined) {
      const n = Math.min(skip, data.out.length), t = data.out.slice(n), bad = t.indexOf("\x01");
      skip -= n;
      if (bad < 0) { seen += t.length; on.out(t); } else { on.out(t.slice(0, bad)); on.bad(t.slice(bad + 1)); }
    } else if (data.state === undefined) on.window(data);
    else if (data.state === 2) on.ask();
    else {
      if (data.problem) on.bad(t(/calls itself/.test(data.problem) ? "tooDeep" : /too much text/.test(data.problem) ? "tooLong" : "tooFull") + "\n");
      worker.terminate();
      on.end(data.state);
    }
  };
  worker.onerror = () => on.lost();
  go();
  return { type(t) { answers.push(t); go(); }, tell(call, args) { worker.postMessage({ call, args }); }, stop() { worker.terminate(); } };
}

// ---- on the computer

function computer() {
  let language = "en";
  async function call(what, body, values = {}) {
    const get = body === undefined;
    try {
      const r = await fetch(`../api/${what}?${new URLSearchParams({ ...values, language })}`, get ? {} : { method: "POST", body });
      return await r.json();
    } catch { return { lost: true, error: "" }; }
  }
  const alive = async () => {
    try {
      const r = (await fetch("../api/alive")).body.getReader();
      while (!(await r.read()).done) {}
    } catch {}
    document.dispatchEvent(new CustomEvent("lost"));
  };
  alive();
  return {
    read: s => call("read", s), write: tree => call("write", letters(tree)), check: (s, name) => call("check", s, { name }), steps: (s, name) => call("steps", s, { name }),
    speak(l) { language = l; },
    run: (code, on, name) => stream("run", code, on, { name, language }),
    build: (name, on) => stream("build", "", on, { name, language }),
    files: () => call("files"), open: name => call("file", undefined, { name }), save: (name, text, was) => call("save", text, { name, was }),
  };
  function stream(what, body, on, values) {
    let stopped = false;
    (async () => {
      let code = 1, rest = "";
      try {
        const r = await fetch(`../api/${what}?${new URLSearchParams(values)}`, { method: "POST", body });
        const reader = r.body.pipeThrough(new TextDecoderStream()).getReader();
        for (let part; !(part = await reader.read()).done;) {
          const lines = (rest + part.value).split("\n");
          rest = lines.pop();
          for (const l of lines) {
            if (!l || stopped) continue;
            const news = JSON.parse(l);
            if (news.out) on.out(news.out);
            if (news.bad) on.bad(news.bad);
            if ("end" in news) code = news.end;
          }
        }
        const problem = rest && JSON.parse(rest).error;
        if (problem) on.bad(problem);
      } catch { if (!stopped) return on.lost(); }
      if (!stopped) on.end(code);
    })();
    return { type: t => call("type", t + "\n"), stop() { stopped = true; return call("stop", ""); } };
  }
}

export const start = async () => onComputer ? computer() : web();

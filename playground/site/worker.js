// Runs the program away from the page, so that a loop without end can't block it.
importScripts("web.js");
let wasm, start;
const text = new TextDecoder(), bytes = new TextEncoder();
const memory = () => new Uint8Array(wasm.exports.memory.buffer);
const read = (p, n) => text.decode(memory().subarray(p, p + n));
const give = s => { const b = bytes.encode(s), p = wasm.exports.room(b.length); memory().set(b, p); };

let waiting = "", size = 0, last = 0;
function flush() { for (let i = 0; i < waiting.length; i += 10000) postMessage({ out: waiting.slice(i, i + 10000) }); waiting = ""; last = performance.now(); }
const page = {
  out(p, n) {
    waiting += read(p, n);
    size += n;
    if (size > 1e6) throw new Error("too much");
    if (performance.now() - last > 60) flush();
  },
  now: () => Date.now() / 1000,
  wait(s) { flush(); const end = performance.now() + s * 1000; while (performance.now() < end) {} },
  date() {
    const d = new Date(), two = n => String(n).padStart(2, "0");
    give(`${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`);
    return 0;
  },
  web(a, an, m, mn, h, hn, d, dn) {
    const address = read(a, an), method = read(m, mn) || "GET", headers = read(h, hn), data = read(d, dn);
    flush();
    try {
      const x = new XMLHttpRequest();
      x.open(method, address, false);
      for (const l of headers.split("\n")) if (l) x.setRequestHeader(l.slice(0, l.indexOf(":")), l.slice(l.indexOf(":") + 1).trim());
      x.send(method === "GET" ? null : data);
      if (x.status >= 400) { give(`"${address}" answered ${x.status}${x.status === 404 ? " (this page doesn't exist)" : ""}`); return -1; }
      give(x.responseText);
      return 0;
    } catch {
      give(`can't read "${address}" from a web page (many sites only answer to real programs: use Colibri on your computer)`);
      return -1;
    }
  },
  game_text(k, p, n) { if (game) { const at = game.call.set_text(k, n); game.bytes(at, n).set(memory().subarray(p, p + n)); } },
  game_colors(p, n) { if (game) { const at = game.call.set_pixels(n); game.bytes(at, n * 8).set(memory().subarray(p, p + n * 8)); } },
  game(p, n, numbers, count, gives) {
    if (!game) { give("this browser is too old to show a window here: it needs Chrome or Edge 137, Firefox 153, Safari 27, or a newer one"); return -1; }
    const c = game.call;
    number = c["do_" + read(p, n)](...new Float64Array(wasm.exports.memory.buffer.slice(numbers, numbers + count * 8)));
    const answer = () => game.text(c.text_of_answer(), c.size_of_text());
    if (c.is_wrong()) { give(answer()); return -1; }
    if (gives === 116) give(answer() + "\0"); // t
    if (gives === 84) { let all = ""; for (let i = 0; i < c.items(); i++) { c.item(i); all += answer() + "\0"; } give(all); } // T
    return 0;
  },
  game_number: () => number,
};

// ---- windows. The program must stop at each image to hear the keys: new browsers can stop WebAssembly
let game, gameCode, number = 0, dots = 2, clip = "", rest = 0, next = 0, wake = () => {}, sound = 0, heard = 0;
const PACE = 1000 / 60, CAN_STOP = !!WebAssembly.Suspending;
const host = {
  out() {},
  say: t => t,
  now: () => Date.now() / 1000,
  page: {
    wait() {}, zone: () => 0, ask: () => 0,
    image: s => { rest = s; },
    open(at, n, w, h, follow) { game.call.size(w * dots, h * dots, dots); postMessage({ open: [w, h, follow] }); },
    show(at, w, h) { const b = game.bytes(at, w * h * 4).slice(); postMessage({ show: [b, w, h] }, [b.buffer]); },
    close: () => postMessage({ close: true }),
    full: on => postMessage({ full: on }),
    copy(at, n) { clip = game.text(at, n); postMessage({ copy: clip }); },
    paste: () => (game.give(clip), 1),
    sound: () => { sound = sound || setInterval(play, 20); },
    // no graphics card here: the processor draws
    ...Object.fromEntries(["start", "picture", "forget", "letter", "begin", "run", "read", "write", "show"].map(n => ["card_" + n, () => 0])),
  },
};
function play() {
  const now = performance.now();
  for (heard = Math.max(heard, now); heard < now + 80; heard += 1024 / 44.1) postMessage({ hear: new Float32Array(game.bytes(game.call.mix(1024), 8192).slice().buffer) });
}
async function image(s) {
  if (!game.call.do_running(s) && game.call.is_wrong()) return 0;
  const c = game.call;
  postMessage({ after: { typing: c.typing(), writing: c.writing(), asked: c.asked() } });
  if (sound) play();
  let now = performance.now();
  next = now - next > 250 ? now : next + PACE;
  if (rest > 0) { await new Promise(go => { wake = go; setTimeout(go, rest * 1000); }); wake = () => {}; next = performance.now(); }
  else await new Promise(go => setTimeout(go, Math.max(next - now, 0)));
  c.clean();
  return c.do_running(0);
}
page.game_image = CAN_STOP ? new WebAssembly.Suspending(image) : () => 0;
function happened({ call, args }) {
  if (!game) return;
  if (call === "clip") clip = args[0];
  else if (call === "text") { game.give(args[0]); game.call.text(); }
  else game.call[call](...args);
  wake();
}
const ready = WebAssembly.compileStreaming(fetch("colibri.wasm")).then(m => { start = () => WebAssembly.instantiate(m, { page }); });

onmessage = async e => {
  if (e.data.call) return happened(e.data);
  await ready;
  game = null;
  if (CAN_STOP && /^\s*import\b.*\b(game|ui)\b/m.test(e.data.code)) {
    gameCode = gameCode || await WebAssembly.compileStreaming(fetch("game.wasm"));
    game = await machine(gameCode, new Map(), host);
    game.call.start();
    dots = e.data.dots;
    next = heard = 0;
  }
  wasm = await start(); // a new memory each time
  waiting = ""; size = 0;
  let state, problem;
  try {
    give(e.data.language);
    wasm.exports.speak();
    give([e.data.code, ...e.data.answers].join("\0"));
    state = await (CAN_STOP ? WebAssembly.promising(wasm.exports.run) : wasm.exports.run)(e.data.seed);
  } catch (x) {
    state = 1;
    problem = x instanceof RangeError ? "a function calls itself too many times without stopping (a web page has little room for this, Colibri on your computer goes much further)"
      : x.message === "too much" ? "this program shows too much text for a web page"
      : "this program needs more memory than a web page has";
  }
  flush();
  clearInterval(sound);
  sound = 0;
  postMessage({ state, problem });
};

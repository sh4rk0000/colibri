// Runs the program away from the page, so that a loop without end can't block it.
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
};
const ready = WebAssembly.compileStreaming(fetch("colibri.wasm")).then(m => { start = () => WebAssembly.instantiate(m, { page }); });

onmessage = async e => {
  await ready;
  wasm = await start(); // a new memory each time
  waiting = ""; size = 0;
  let state, problem;
  try {
    give(e.data.language);
    wasm.exports.speak();
    give([e.data.code, ...e.data.answers].join("\0"));
    state = wasm.exports.run(e.data.seed);
  } catch (x) {
    state = 1;
    problem = x instanceof RangeError ? "a function calls itself too many times without stopping (a web page has little room for this, Colibri on your computer goes much further)"
      : x.message === "too much" ? "this program shows too much text for a web page"
      : "this program needs more memory than a web page has";
  }
  flush();
  postMessage({ state, problem });
};

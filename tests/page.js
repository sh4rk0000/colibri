// Runs a page made by `coli build --web` without a browser, and prints what the program writes.
//   node page.js game.html 3 +parts/photo.jpg /tmp/room more...      (or: jsc page.js -- game.html ...)
// The files with a + are put in the page too. The first argument of the program is a folder, that we make.
// 3 is COLIBRI_NO_WINDOW: a number of images, or a file with what the user does. Each question gets the answer 20.
"use strict";
const node = typeof process !== "undefined";
let [page, images, ...args] = node ? process.argv.slice(2) : arguments;
const fs = node && require("fs");
const read = node ? f => new Uint8Array(fs.readFileSync(f)) : f => readFile(f, "binary");
const say = node ? t => fs.writeSync(1, t) : t => print(t.replace(/\n$/, ""));
// letter by letter, as bytes: enough for a small engine that has no TextDecoder
const join = b => { let s = ""; for (let i = 0; i < b.length; i += 4096) s += String.fromCharCode(...b.subarray(i, i + 4096)); return s; };
if (!globalThis.TextDecoder) {
    globalThis.TextDecoder = class { decode(b) { return decodeURIComponent(escape(join(b))); } };
    globalThis.TextEncoder = class { encode(t) { return Uint8Array.from(unescape(encodeURIComponent(t)), c => c.charCodeAt(0)); } };
}
if (!node) args = args.map(a => decodeURIComponent(escape(a)));
const bytesOf = t => Uint8Array.from(atob(t), c => c.charCodeAt(0));

async function run() {
    const html = new TextDecoder().decode(read(page));
    const code = bytesOf(/id="program">([^<]*)</.exec(html)[1]);
    const files = new Map([...html.matchAll(/data-file="([^"]*)">([^<]*)</g)].map(m => [m[1], bytesOf(m[2])]));
    for (const a of args.filter(a => a.startsWith("+"))) files.set(a.slice(1), read(a.slice(1)));
    args = args.filter(a => !a.startsWith("+"));
    if (args[0]) files.set(args[0].replace(/^\//, "") + "/", new Uint8Array(0));
    const env = { COLIBRI_NO_WINDOW: images, NO_COLOR: "1" };
    if (!/^\d+$/.test(images)) env.COLIBRI_NO_WINDOW = "keys", files.set("keys", read(images));
    const said = ["", "", ""];
    let shift = 0, turns = 0;
    const later = s => { shift += s; };
    const noCard = Object.fromEntries(["start", "picture", "forget", "letter", "begin", "run", "read", "write", "show"].map(n => ["card_" + n, () => 0]));
    const host = {
        out: (which, b) => { said[which] += join(b); },
        now: () => Date.now() / 1000 + shift,
        env,
        say: t => t,
        page: { wait: later, image: () => {}, zone: () => 0, ask: now => (program.give("20"), 1), open() {}, show() {}, close() {}, full() {}, copy() {}, paste: () => 0, sound() {}, ...noCard, fetch: () => program.call.got(0) },
    };
    const source = /async function machine[\s\S]*?\n}\n/.exec(html)[0];
    const program = await new Function(source + "return machine")()(code, files, host);
    program.give(args.map(a => a + "\0").join(""));
    while (program.turn()) turns++;
    const text = t => new TextDecoder().decode(Uint8Array.from(t, c => c.charCodeAt(0)));
    if (said[2]) say("ERROR " + text(said[2]) + "\n");
    say(text(said[1].replaceAll("\x1b[2J\x1b[H", "")));
}
run().catch(e => say("BROKEN " + e + "\n" + e.stack));

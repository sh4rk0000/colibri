// What people see and touch: the text, the window, the keys, the sounds. See web.js for the rest.
{
    const $ = id => document.getElementById(id);
    const page = document.body, line = $("line");
    const bytesOf = t => Uint8Array.from(atob(t.trim()), c => c.charCodeAt(0));
    const fromBytes = b => {
        let s = "";
        for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
        return btoa(s);
    };
    const words = WORDS.words || {}; // the language of who made the page, see src/language.rs
    const say = t => words[t] || t;
    let program;       // see web.js
    let opened = false; // it has a window
    let wants = null;  // what the program waits for
    let ended = false;

    // ---- text, with the colors of a terminal
    const COLORS = { 31: "red", 32: "green", 33: "yellow", 34: "blue", 35: "pink", 36: "cyan", 97: "white", 90: "gray", 1: "bold" };
    const readers = [, new TextDecoder(), new TextDecoder()];
    let written = [], paint = "";
    function out(which, bytes) {
        const t = readers[which].decode(bytes, { stream: true });
        if (which === 2) return void ($("error").textContent += t);
        t.split(/\x1b\[([0-9]*)([mJH])/).forEach((part, i, all) => {
            if (i % 3 === 0 && part) written.push([paint, part]);
            if (i % 3 === 1 && all[i + 1] === "m") paint = COLORS[part] || "";
            if (i % 3 === 1 && all[i + 1] === "J") written = [null];
        });
    }
    function showText() {
        const text = $("text");
        for (const w of written) {
            if (!w) text.textContent = "";
            else {
                const s = document.createElement("span");
                s.className = w[0];
                s.textContent = w[1];
                text.append(s);
            }
        }
        while (text.childNodes.length > 20000) text.firstChild.remove();
        if (written.length && !opened) scrollTo(0, page.scrollHeight);
        if (opened) text.scrollTop = text.scrollHeight;
        written = [];
    }

    // ---- what the program saves stays in the browser
    const KEY = "colibri " + location.pathname + " ";
    const files = new Map(), saves = new Map();
    for (const f of document.querySelectorAll("script[data-file]")) files.set(f.dataset.file, bytesOf(f.textContent));
    const given = new Set(files.keys());
    try {
        for (let i = 0; i < localStorage.length; i++) {
            const k = localStorage.key(i);
            if (!k.startsWith(KEY)) continue;
            const t = localStorage.getItem(k);
            if (t === "-") files.delete(k.slice(KEY.length));
            else files.set(k.slice(KEY.length), bytesOf(t));
        }
    } catch (e) {} // a private window: the program starts without them
    let told = false;
    function save() {
        try {
            for (const [name, b] of saves) {
                if (b) localStorage.setItem(KEY + name, fromBytes(b));
                else if (given.has(name)) localStorage.setItem(KEY + name, "-");
                else localStorage.removeItem(KEY + name);
            }
        } catch (e) {
            if (!told) written.push(["gray", say("This browser can't keep what this program saves: it will be gone with the page.") + "\n"]);
            told = true;
        }
        saves.clear();
    }
    setInterval(() => saves.size && save(), 500);
    addEventListener("pagehide", save);

    // ---- the program works, then waits
    const PACE = 1000 / 60;
    let next = 0, frame = 0, timer = 0;
    function work() {
        wants = null;
        const goes = program.turn();
        showText();
        if (!goes) return finish();
        if (opened) win.after();
        if (wants.image === undefined) return;
        if (wants.image > 0) timer = setTimeout(again, wants.image * 1000);
        else frame = requestAnimationFrame(images);
    }
    function again() {
        clearTimeout(timer);
        cancelAnimationFrame(frame);
        next = performance.now() + PACE;
        work();
    }
    // 60 images per second, on any screen. When the screen or the computer is slower, some are not shown.
    function images(now) {
        const start = performance.now();
        if (next - now > 4) return void (frame = requestAnimationFrame(images));
        if (now - next > 250) next = now;
        for (let n = 0; ; n++) {
            next += PACE;
            cancelAnimationFrame(frame);
            work();
            if (ended || !wants || wants.image !== 0 || n > 2 || now - next < PACE * .75 || performance.now() - start > 8) break;
        }
    }
    // Something happened. `soon`: with the next image, else now (a phone only shows its keyboard then).
    function wake(soon) {
        if (!wants || !(wants.image > 0)) return;
        if (!soon) return again();
        clearTimeout(timer);
        wants.image = 0;
        next = 0;
        frame = requestAnimationFrame(images);
    }
    function finish() {
        ended = true;
        save();
        $("end").hidden = false;
        if (opened) win.stop();
        else $("end").scrollIntoView();
    }
    $("end").firstChild.textContent = say("Start again");
    $("end").firstChild.onclick = () => location.reload();
    line.firstChild.setAttribute("aria-label", say("Your answer"));

    line.onsubmit = e => {
        e.preventDefault();
        const t = line.firstChild.value;
        written.push(["white", t + "\n"]);
        line.hidden = true;
        line.firstChild.value = "";
        program.give(t);
        work();
    };

    // ---- the window
    const win = makeWindow({
        screen: $("screen"),
        typist: $("typist"),
        keys: $("keys"),
        room: () => [innerWidth, innerHeight],
        mine: e => e.target !== line.firstChild,
        call: new Proxy({}, { get: (_, name) => name === "text" ? t => (program.give(t), program.call.text()) : program.call[name] }),
        mix: n => new Float32Array(program.call.memory.buffer, program.call.mix(n), n * 2),
        state: () => ({ typing: program.call.typing(), writing: program.call.writing(), asked: program.call.asked() }),
        wake,
    });

    // ---- what the C code asks for
    const host = {
        out,
        say,
        env: { COLIBRI_LANG: WORDS.name || "en" },
        save: (name, b) => saves.set(name, b && b.slice()),
        now: () => (performance.timeOrigin + performance.now()) / 1000,
        page: {
            wait: s => { wants = {}, setTimeout(work, s * 1000); },
            zone: t => new Date(t * 1000).getTimezoneOffset() * -60,
            ask(now) {
                if (now) {
                    showText();
                    const t = prompt("");
                    if (t !== null) program.give(t);
                    return t !== null;
                }
                wants = {};
                line.hidden = false;
                setTimeout(() => (line.firstChild.focus(), line.scrollIntoView()));
                return 1;
            },
            image: rest => { wants = { image: rest }; },
            fetch(...a) {
                const t = i => program.text(a[i], a[i + 1]);
                const method = t(2) || "GET", data = a[7] || method[0] === "P" ? program.bytes(a[6], a[7]).slice() : undefined;
                const headers = t(4).split("\n").map(h => /^([^:]+):\s*(.*)$/.exec(h)).filter(h => h).map(h => [h[1], h[2]]);
                const got = (status, b) => (program.give(b), program.call.got(status));
                if (a[8]) { // the program can't stop here: the browser waits too
                    const r = new XMLHttpRequest();
                    try {
                        r.open(method, t(0), false);
                        r.overrideMimeType("text/plain; charset=x-user-defined");
                        for (const h of headers) r.setRequestHeader(...h);
                        r.send(data);
                        got(r.status, Uint8Array.from(r.responseText, c => c.charCodeAt(0) & 255));
                    } catch (e) {
                        got(0, "");
                    }
                    return;
                }
                wants = {};
                fetch(t(0), { method, headers, body: data })
                    .then(async r => got(r.status, new Uint8Array(await r.arrayBuffer())))
                    .catch(() => got(0, ""))
                    .then(work);
            },
            open(at, n, w, h, follow) {
                document.title = program.text(at, n) || document.title;
                opened = true;
                page.classList.add("window");
                win.open(w, h, follow);
            },
            show: (at, w, h) => win.show(program.bytes(at, w * h * 4), w, h),
            close: () => { $("screen").hidden = true; },
            full: on => win.full(on),
            copy: (at, n) => win.copy(program.text(at, n)),
            paste: () => (program.give(win.paste()), 1),
            sound: () => win.sound(),
            ...(window.makeCard ? makeCard({ bytes: (at, n) => program.bytes(at, n), text: (at, n) => program.text(at, n), paint: win.paint }) : {}),
        },
    };
    machine(bytesOf($("program").textContent), files, host).then(
        p => {
            program = p;
            const word = a => { try { return decodeURIComponent(a); } catch (e) { return a; } }; // some sites add their own
            program.give(location.search.slice(1).split("&").filter(a => a).map(a => word(a) + "\0").join(""));
            work();
        },
        e => {
            out(2, new TextEncoder().encode(say("This browser is too old for this page: it needs Chrome or Edge 95, Firefox 100 or Safari 15.2, or a newer one.") + "\n\n" + e));
            showText();
        },
    );
}

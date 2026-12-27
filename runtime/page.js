// What people see and touch: the text, the window, the keys, the sounds. See web.js for the rest.
{
    const $ = id => document.getElementById(id);
    const screen = $("screen"), page = document.body, typist = $("typist"), line = $("line");
    const touch = matchMedia("(pointer: coarse)").matches;
    const bytesOf = t => Uint8Array.from(atob(t.trim()), c => c.charCodeAt(0));
    const fromBytes = b => {
        let s = "";
        for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192));
        return btoa(s);
    };
    const words = WORDS[navigator.language.slice(0, 2)] || {}; // from languages/
    const say = t => words[t] || t;
    let program;       // see web.js
    let win = null;    // {w, h, follow} when the program has a window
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
        if (written.length && !win) scrollTo(0, page.scrollHeight);
        if (win) text.scrollTop = text.scrollHeight;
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
        if (win) afterTurn();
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
        typist.blur();
        $("keys").hidden = true;
        $("end").hidden = false;
        if (audio && win) audio.suspend();
        if (document.fullscreenElement) document.exitFullscreen();
        if (!win) $("end").scrollIntoView();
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
    const pen = screen.getContext("2d", { alpha: false });
    function layout() {
        const dots = Math.min(devicePixelRatio || 1, 2), big = touch || document.fullscreenElement;
        let w = innerWidth, h = innerHeight;
        if (win.follow) {
            if (!big) w = Math.min(w, win.w), h = Math.min(h, win.h);
        } else {
            const k = Math.min(w / win.w, h / win.h, big ? Infinity : 1);
            w = win.w * k, h = win.h * k;
        }
        program.call.size(Math.max(Math.round(w * dots), 1), Math.max(Math.round(h * dots), 1), dots);
        win.dots = dots;
    }
    for (const what of ["resize", "fullscreenchange"]) addEventListener(what, () => win && !ended && (layout(), wake(true)));

    function afterTurn() {
        const typing = program.call.typing(), at = document.activeElement;
        if (typing && !touch && line.hidden && at !== typist) typist.hidden = false, typist.focus({ preventScroll: true });
        if (touch) showKeys();
        if (navigator.getGamepads) pads();
        pump();
    }

    // ---- keys. The program sees the letter that is written on the key, on any keyboard.
    const NAMES = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", " ", "Enter", "Escape", "Tab", "Backspace", "Delete", "Home", "End", "PageUp", "PageDown", "Shift", "Control"];
    const mac = /Mac|iPhone|iPad/.test(navigator.platform);
    const held = new Map();
    const letter = t => (/^[a-z]$/i.test(t) ? t.toLowerCase().charCodeAt(0) - 97 : -1);
    function keyOf(e) {
        const digit = /^Digit(\d)$/.exec(e.code) || /^(\d)$/.exec(e.key);
        if (digit) return 26 + Number(digit[1]);
        const name = NAMES.indexOf(e.key);
        if (name >= 0) return 36 + name;
        const k = letter(e.key);
        return k < 0 && /^Key[A-Z]$/.test(e.code) && (e.key.length > 1 || e.altKey) ? letter(e.code[3]) : k;
    }
    addEventListener("keydown", e => {
        gesture();
        if (!win || ended || e.target === line.firstChild || e.isComposing) return;
        const k = keyOf(e), command = e.metaKey || (e.ctrlKey && !e.altKey);
        program.call.key(k, 1, command || (mac && e.altKey && k >= 36 && k <= 39));
        if (e.metaKey && k < 50) program.call.key(k, 0, 0); // a Mac doesn't say when it goes up
        else held.set(e.code, k);
        const letters = document.activeElement === typist && (k < 36 || k === 40);
        if (k >= 36 && k < 50 && !letters && !command) e.preventDefault(); // else the page would scroll
        wake(true);
    });
    addEventListener("keyup", e => {
        if (!win || ended || !held.has(e.code)) return;
        program.call.key(held.get(e.code), 0, 0);
        held.delete(e.code);
        wake(true);
    });
    const KEPT = touch ? "." : ""; // the keyboard of a phone only says that a letter was deleted when there is one
    const typed = e => {
        if (e.isComposing || typist.value === KEPT) return; // an accent waits for its letter
        if (typist.value.length < KEPT.length) for (const down of [1, 0]) program.call.key(44, down, 0);
        else {
            program.give(typist.value.slice(KEPT.length));
            program.call.text();
        }
        typist.value = KEPT;
        wake(true);
    };
    typist.value = KEPT;
    typist.addEventListener("input", typed);
    typist.addEventListener("compositionend", () => typed({}));
    const away = () => {
        if (!win || ended) return;
        held.clear();
        program.call.away();
        wake(true);
    };
    addEventListener("blur", away);

    let clip = "";
    addEventListener("paste", e => (clip = e.clipboardData.getData("text")));

    // ---- mouse and fingers
    const BUTTONS = [0, 2, 1];
    let finger = null, right = false;
    function mouse(e) {
        const r = screen.getBoundingClientRect();
        program.call.mouse((e.clientX - r.left) * screen.width / r.width, (e.clientY - r.top) * screen.height / r.height);
    }
    screen.addEventListener("pointerdown", e => {
        gesture();
        if (ended || (finger !== null && finger !== e.pointerId)) return;
        finger = e.pointerId;
        screen.setPointerCapture(finger);
        right = e.button === 0 && e.ctrlKey && mac;
        mouse(e);
        program.call.button(right ? 1 : BUTTONS[e.button] || 0, 1);
        e.preventDefault();
        if (document.activeElement !== typist) screen.focus({ preventScroll: true });
        wake(touch);
    });
    screen.addEventListener("pointermove", e => {
        if (ended || (finger !== null && finger !== e.pointerId)) return;
        mouse(e);
        wake(true);
    });
    const up = e => {
        gesture();
        if (ended || finger !== e.pointerId) return;
        mouse(e);
        if (!e.buttons) finger = null;
        program.call.button(right ? 1 : BUTTONS[e.button] || 0, 0);
        wake(false);
        if (touch) program.call.writing() ? (typist.hidden = false, typist.focus({ preventScroll: true })) : typist.blur();
    };
    screen.addEventListener("pointerup", up);
    screen.addEventListener("pointercancel", up);
    screen.addEventListener("contextmenu", e => e.preventDefault());
    screen.addEventListener("wheel", e => {
        if (ended) return;
        const by = e.deltaY;
        program.call.wheel(e.deltaMode ? by / 3 : by / (Math.abs(by) < 100 ? 40 : 100)); // a touchpad, or a wheel
        e.preventDefault();
        wake(true);
    }, { passive: false });

    // On a phone, buttons for the keys that the program looks at.
    let shown = "";
    function showKeys() {
        const asked = program.call.asked(), has = k => (asked >> BigInt(k)) & 1n;
        const list = [], arrows = [36, 37, 38, 39].filter(has);
        const at = [[16, 16], [152, 16], [84, 84], [84, 16]];
        for (const k of arrows) list.push([k, "◀▶▲▼"[k - 36], "left", ...at[k - 36]]);
        const others = [];
        if (has(40)) others.push([40, "space"]);
        else if (has(41)) others.push([41, "enter"]);
        for (let k = 0; k < 36 && others.length < 4; k++) {
            if (has(k) && !(arrows.length && "wasdqz".includes(String.fromCharCode(97 + k)))) others.push([k, (k < 26 ? String.fromCharCode(65 + k) : k - 26) + ""]);
        }
        others.forEach(([k, name], i) => list.push([k, name, "right", 16 + (i % 2) * 96, 16 + (i >> 1) * 68]));
        if (shown === String(list)) return;
        shown = String(list);
        $("keys").textContent = "";
        $("keys").hidden = false;
        for (const [k, name, side, x, y] of list) {
            const b = document.createElement("button");
            b.textContent = name;
            b.style[side] = x + "px";
            b.style.bottom = `calc(${y}px + env(safe-area-inset-bottom))`;
            const press = down => e => {
                gesture();
                e.preventDefault();
                b.classList.toggle("down", down);
                program.call.key(k, down, 0);
                wake(true);
            };
            b.onpointerdown = press(true);
            b.onpointerup = b.onpointercancel = press(false);
            b.oncontextmenu = e => e.preventDefault();
            $("keys").append(b);
        }
    }

    // ---- gamepads
    const PAD = [0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 8, 9, 14, 15, 12, 13];
    const there = [];
    function pads() {
        const all = navigator.getGamepads();
        for (let i = 0; i < 4; i++) {
            const p = all[i];
            if (!p && !there[i]) continue;
            there[i] = !!p;
            let down = 0;
            const s = p ? p.axes : [];
            if (p) PAD.forEach((b, k) => p.buttons[b] && p.buttons[b].pressed && (down |= 1 << k));
            program.call.pad(i, !!p, down, s[0] || 0, s[1] || 0, s[2] || 0, s[3] || 0);
        }
    }

    // ---- sounds: small pieces, prepared a little before they are heard
    const RATE = 44100, PIECE = 512;
    let audio = null, audioAt = 0, silent = 0;
    function pump() {
        if (!audio || (ended && win)) return;
        if (audio.state !== "running") { // not allowed yet: the time goes on without a sound
            const now = performance.now();
            for (silent = Math.max(silent, now - 100); silent < now; silent += PIECE / RATE * 1000) program.call.mix(PIECE);
            return;
        }
        if (audioAt < audio.currentTime) audioAt = audio.currentTime + .01;
        while (audioAt < audio.currentTime + .06) {
            const from = new Float32Array(program.call.memory.buffer, program.call.mix(PIECE), PIECE * 2);
            const b = audio.createBuffer(2, PIECE, RATE), l = b.getChannelData(0), r = b.getChannelData(1);
            for (let i = 0; i < PIECE; i++) l[i] = from[i * 2], r[i] = from[i * 2 + 1];
            const s = audio.createBufferSource();
            s.buffer = b;
            s.connect(audio.destination);
            s.start(audioAt);
            audioAt += PIECE / RATE;
        }
    }
    let full = false; // wanted, for the next time that the browser allows it
    function gesture() {
        if (audio && audio.state !== "running" && !(ended && win)) audio.resume();
        if (full) document.documentElement.requestFullscreen().catch(() => {});
        full = false;
    }
    document.addEventListener("visibilitychange", () => {
        if (document.hidden) away();
        if (audio) document.hidden ? audio.suspend() : audio.resume();
    });

    // ---- what the C code asks for
    const host = {
        out,
        say,
        env: { LANG: navigator.language },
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
                win = { w, h, follow };
                page.classList.add("window");
                screen.hidden = false;
                layout();
                screen.focus({ preventScroll: true });
            },
            show(at, w, h) {
                if (screen.width !== w || screen.height !== h) {
                    screen.width = w;
                    screen.height = h;
                    screen.style.width = w / win.dots + "px";
                    screen.style.height = h / win.dots + "px";
                }
                pen.putImageData(new ImageData(new Uint8ClampedArray(program.call.memory.buffer, at, w * h * 4), w, h), 0, 0);
            },
            close: () => { screen.hidden = true; },
            full(on) {
                if (!document.documentElement.requestFullscreen) return; // an iPhone
                if (!on) full = false, document.fullscreenElement && document.exitFullscreen();
                else if (!document.fullscreenElement) document.documentElement.requestFullscreen().catch(() => (full = true));
            },
            copy(at, n) {
                clip = program.text(at, n);
                if (navigator.clipboard) navigator.clipboard.writeText(clip).catch(() => {});
            },
            paste: () => (program.give(clip), 1),
            sound() {
                const Audio = window.AudioContext || window.webkitAudioContext;
                if (!Audio) return;
                audio = new Audio({ sampleRate: RATE });
                setInterval(pump, 20);
            },
        },
    };
    machine(bytesOf($("program").textContent), files, host).then(
        p => {
            program = p;
            program.give(location.search.slice(1).split("&").filter(a => a).map(a => decodeURIComponent(a) + "\0").join(""));
            work();
        },
        e => {
            out(2, new TextEncoder().encode(say("This browser is too old for this page: it needs Chrome or Edge 95, Firefox 100 or Safari 15.2, or a newer one.") + "\n\n" + e));
            showText();
        },
    );
}

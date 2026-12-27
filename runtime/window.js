// The window of a program in a page: its picture, the keys, the mouse, the fingers, the gamepads and
// the sounds. page.js uses it, and the page to try Colibri too.
//
// makeWindow(parts) where parts has
//   screen, typist, keys    a canvas, an input that nobody sees, and a place for the buttons of a phone
//   room()                  [width, height] of the place for it
//   mine(event)             is this key for the program?
//   call                    size, key, text, mouse, button, wheel, away, pad: see game_system.c
//   mix(n)                  the next n pairs of numbers of the sound. Without it, somebody calls `hear`
//   state()                 {typing, writing, asked}
//   grow()                  the window may be bigger than what the program asked for (it can be missing)
//   wake(soon)              something happened. `soon`: with the next image is enough
"use strict";

function makeWindow({ screen, typist, keys, room, mine, call, mix, state, wake, grow }) {
    const touch = matchMedia("(pointer: coarse)").matches;
    let size = null; // {w, h, follow}: what the program asked for
    let dots = 1;    // real points for one of the page
    const pen = screen.getContext("2d", { alpha: false });
    const focus = e => e.focus({ preventScroll: true });
    function layout() {
        const big = touch || document.fullscreenElement || (grow && grow());
        let [w, h] = room();
        dots = Math.min(devicePixelRatio || 1, 2);
        if (size.follow) {
            if (!big) w = Math.min(w, size.w), h = Math.min(h, size.h);
        } else {
            const k = Math.min(w / size.w, h / size.h, big ? Infinity : 1);
            w = size.w * k, h = size.h * k;
        }
        call.size(Math.max(Math.round(w * dots), 1), Math.max(Math.round(h * dots), 1), dots);
    }
    for (const what of ["resize", "fullscreenchange"]) addEventListener(what, () => size && (layout(), wake(true)));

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
        if (!size || !mine(e) || e.isComposing) return;
        const k = keyOf(e), command = e.metaKey || (e.ctrlKey && !e.altKey);
        call.key(k, 1, command || (mac && e.altKey && k >= 36 && k <= 39));
        if (e.metaKey && k < 50) call.key(k, 0, 0); // a Mac doesn't say when it goes up
        else held.set(e.code, k);
        const letters = document.activeElement === typist && (k < 36 || k === 40);
        if (k >= 36 && k < 50 && !letters && !command) e.preventDefault(); // else the page would scroll
        wake(true);
    });
    addEventListener("keyup", e => {
        if (!size || !held.has(e.code)) return;
        call.key(held.get(e.code), 0, 0);
        held.delete(e.code);
        wake(true);
    });
    const KEPT = touch ? "." : ""; // the keyboard of a phone only says that a letter was deleted when there is one
    const typed = e => {
        if (!size || e.isComposing || typist.value === KEPT) return; // an accent waits for its letter
        if (typist.value.length < KEPT.length) for (const down of [1, 0]) call.key(44, down, 0);
        else call.text(typist.value.slice(KEPT.length));
        typist.value = KEPT;
        wake(true);
    };
    typist.value = KEPT;
    typist.addEventListener("input", typed);
    typist.addEventListener("compositionend", () => typed({}));
    const away = () => {
        if (!size) return;
        held.clear();
        call.away();
        wake(true);
    };
    addEventListener("blur", away);

    let clip = "";
    addEventListener("paste", e => {
        clip = e.clipboardData.getData("text");
        if (call.clip) call.clip(clip);
    });

    // ---- mouse and fingers
    const BUTTONS = [0, 2, 1];
    let finger = null, right = false;
    function mouse(e) {
        const r = screen.getBoundingClientRect();
        call.mouse((e.clientX - r.left) * screen.width / r.width, (e.clientY - r.top) * screen.height / r.height);
    }
    screen.addEventListener("pointerdown", e => {
        gesture();
        if (!size || (finger !== null && finger !== e.pointerId)) return;
        finger = e.pointerId;
        screen.setPointerCapture(finger);
        right = e.button === 0 && e.ctrlKey && mac;
        mouse(e);
        call.button(right ? 1 : BUTTONS[e.button] || 0, 1);
        e.preventDefault();
        if (document.activeElement !== typist) focus(screen);
        wake(touch);
    });
    screen.addEventListener("pointermove", e => {
        if (!size || (finger !== null && finger !== e.pointerId)) return;
        mouse(e);
        wake(true);
    });
    const up = e => {
        gesture();
        if (!size || finger !== e.pointerId) return;
        mouse(e);
        if (!e.buttons) finger = null;
        call.button(right ? 1 : BUTTONS[e.button] || 0, 0);
        wake(false);
        if (touch) state().writing ? (typist.hidden = false, focus(typist)) : typist.blur();
    };
    screen.addEventListener("pointerup", up);
    screen.addEventListener("pointercancel", up);
    screen.addEventListener("contextmenu", e => e.preventDefault());
    screen.addEventListener("wheel", e => {
        if (!size) return;
        const by = e.deltaY;
        call.wheel(e.deltaMode ? by / 3 : by / (Math.abs(by) < 100 ? 40 : 100)); // a touchpad, or a wheel
        e.preventDefault();
        wake(true);
    }, { passive: false });

    // On a phone, buttons for the keys that the program looks at.
    let shown = "";
    function showKeys() {
        const asked = state().asked, has = k => (asked >> BigInt(k)) & 1n;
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
        keys.textContent = "";
        keys.hidden = false;
        for (const [k, name, side, x, y] of list) {
            const b = document.createElement("button");
            b.textContent = name;
            b.style[side] = x + "px";
            b.style.bottom = `calc(${y}px + env(safe-area-inset-bottom))`;
            const press = down => e => {
                gesture();
                e.preventDefault();
                b.classList.toggle("down", down);
                call.key(k, down, 0);
                wake(true);
            };
            b.onpointerdown = press(true);
            b.onpointerup = b.onpointercancel = press(false);
            b.oncontextmenu = e => e.preventDefault();
            keys.append(b);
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
            call.pad(i, !!p, down, s[0] || 0, s[1] || 0, s[2] || 0, s[3] || 0);
        }
    }

    // ---- sounds: small pieces, prepared a little before they are heard
    const RATE = 44100, PIECE = 512;
    let audio = null, audioAt = 0, silent = 0;
    function hear(from) {
        if (!audio || audio.state !== "running") return;
        if (audioAt < audio.currentTime) audioAt = audio.currentTime + .01;
        const n = from.length / 2, b = audio.createBuffer(2, n, RATE), l = b.getChannelData(0), r = b.getChannelData(1);
        for (let i = 0; i < n; i++) l[i] = from[i * 2], r[i] = from[i * 2 + 1];
        const s = audio.createBufferSource();
        s.buffer = b;
        s.connect(audio.destination);
        s.start(audioAt);
        audioAt += n / RATE;
    }
    function pump() {
        if (!audio || !mix) return;
        if (audio.state === "running") {
            while (audioAt < audio.currentTime + .06) hear(mix(PIECE));
            return;
        }
        const now = performance.now(); // not allowed yet: the time goes on without a sound
        for (silent = Math.max(silent, now - 100); silent < now; silent += PIECE / RATE * 1000) mix(PIECE);
    }
    setInterval(pump, 20);
    function resize(w, h) {
        if (screen.width !== w || screen.height !== h) {
            screen.width = w;
            screen.height = h;
        }
        screen.style.width = w / dots + "px";
        screen.style.height = h / dots + "px";
    }
    let full = false; // wanted, for the next time that the browser allows it
    function gesture() {
        if (audio && audio.state !== "running") audio.resume();
        if (full) document.documentElement.requestFullscreen().catch(() => {});
        full = false;
    }
    addEventListener("pointerdown", gesture);
    document.addEventListener("visibilitychange", () => {
        if (document.hidden) away();
        if (audio) document.hidden ? audio.suspend() : audio.resume();
    });

    return {
        open(w, h, follow) {
            size = { w, h, follow };
            layout();
            screen.hidden = false;
            focus(screen);
        },
        show(bytes, w, h) {
            resize(w, h);
            pen.putImageData(new ImageData(new Uint8ClampedArray(bytes.buffer, bytes.byteOffset, w * h * 4), w, h), 0, 0);
        },
        paint(canvas) { // the same, from another canvas
            resize(canvas.width, canvas.height);
            pen.drawImage(canvas, 0, 0);
        },
        // After each turn of the program.
        after() {
            const at = document.activeElement;
            if (state().typing && !touch && (at === screen || at === document.body)) typist.hidden = false, focus(typist);
            if (touch) showKeys();
            if (navigator.getGamepads) pads();
            pump();
        },
        // The program is finished: the last image stays.
        stop() {
            size = null;
            held.clear();
            typist.blur();
            typist.hidden = keys.hidden = true;
            shown = "";
            if (audio) audio.close(), audio = null;
            if (document.fullscreenElement) document.exitFullscreen();
        },
        full(on) {
            if (!document.documentElement.requestFullscreen) return; // an iPhone
            if (!on) full = false, document.fullscreenElement && document.exitFullscreen();
            else if (!document.fullscreenElement) document.documentElement.requestFullscreen().catch(() => (full = true));
        },
        copy(t) {
            clip = t;
            if (navigator.clipboard) navigator.clipboard.writeText(t).catch(() => {});
        },
        paste: () => clip,
        sound() {
            const Audio = window.AudioContext || window.webkitAudioContext;
            if (Audio && !audio) audio = new Audio({ sampleRate: RATE });
        },
        hear,
    };
}

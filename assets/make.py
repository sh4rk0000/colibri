#!/usr/bin/env python3
"""Draws the pictures of the README. Run it after changing the numbers: python3 assets/make.py"""
import os
from math import cos, sin, radians
here = os.path.dirname(os.path.abspath(__file__))
SANS = "-apple-system,BlinkMacSystemFont,'Segoe UI',Helvetica,Arial,sans-serif"
MONO = "ui-monospace,SFMono-Regular,'SF Mono',Menlo,Consolas,'Liberation Mono',monospace"

# name, what it measures, seconds for Colibri, Rust, Python (from bench/run.py on an Apple M4)
SPEED = [
    ("matrix", "decimals in lists", 0.053, 0.105, 14.6),
    ("sort", "5 million numbers", 0.061, 0.109, 3.2),
    ("words", "texts and maps", 0.208, 0.274, 1.5),
    ("fib", "function calls", 0.226, 0.174, 14.2),
    ("sieve", "true/false list", 0.046, 0.033, 3.1),
    ("nbody", "decimals in things", 0.179, 0.124, 31.2),
    ("trees", "many small objects", 0.104, 0.095, 14.2),
]
THEMES = {
    "light": dict(ink="#191919", soft="#59636e", line="#d1d9e0", word="#0b1f1c", a="#00b894", b="#f47230",
                  card="#ffffff", bar="#f6f8fa", edge="#d1d9e0", key="#cf222e", str="#0a6b52", num="#0550ae", fn="#8250df", com="#6e7781"),
    "dark": dict(ink="#efefef", soft="#9198a1", line="#30363d", word="#f0fffb", a="#00a888", b="#e76624",
                 card="#0d1117", bar="#161b22", edge="#30363d", key="#ff7b72", str="#7ee0bf", num="#79c0ff", fn="#d2a8ff", com="#8b949e"),
}

def save(name, w, h, body, label):
    with open(os.path.join(here, name), "w") as f:
        f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{label}">\n{body}\n</svg>\n')

def esc(s): return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")

# ------------------------------------------------------------------ the bird (240 x 240)
def mix(a, b, t):
    p = lambda h: [int(h[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(x + (y - x) * t):02x}" for x, y in zip(p(a), p(b)))
def feather(x, y, angle, length, width, bend=0.0):
    """A blade from (x, y): thin start, widest past the middle, soft tip. Angle 0 = right, 90 = up."""
    a = radians(angle); ux, uy = cos(a), -sin(a); vx, vy = -uy, ux
    def at(t, s): # t along, s across
        k = s + bend * length * t * t
        return f"{x + ux * length * t + vx * k:.1f} {y + uy * length * t + vy * k:.1f}"
    w = width / 2
    return f"M{at(0,-w*.08)}C{at(.3,-w*.9)} {at(.72,-w*1.25)} {at(.97,-w*.25)}Q{at(1.01,0)} {at(.965,w*.3)}C{at(.8,w*1.05)} {at(.35,w*1.0)} {at(0,w*.08)}Z"
def fan(x, y, a0, a1, l0, l1, w0, w1, n, c0, c1, bend, swing0, swing1, ease=1.0, late=0.0):
    """Blades from angle a0 to a1. When the wing goes down, the first one turns by swing0, the last by swing1:
    the wing closes like a fan, and each blade is a little late on the one before."""
    out = []
    for i in range(n):
        t = i / (n - 1); e = t ** ease
        turn = swing0 + (swing1 - swing0) * t
        out.append(f'<path class="f" style="--up:{-turn * .16:.1f}deg;--down:{turn:.1f}deg;--d:{late + t * .07:.3f}s;transform-origin:{x}px {y}px" '
                   f'd="{feather(x, y, a0 + (a1 - a0) * t, l0 + (l1 - l0) * e, w0 + (w1 - w0) * t, bend)}" fill="{mix(c0, c1, t)}"/>')
    return "".join(out[::-1])

def bird():
    back = fan(148, 114, 84, 128, 104, 60, 17, 18, 6, "#4a72ff", "#1b4fb8", -.10, -62, -34, late=.03)
    front = fan(140, 118, 131, 198, 128, 50, 20, 20, 9, "#35d6ff", "#00a58c", .12, -58, -12, .8)
    cover = fan(142, 120, 135, 200, 64, 32, 17, 15, 6, "#8df0ff", "#19cfa6", .10, -50, -10, late=.02)
    tail = fan(110, 178, 208, 250, 58, 50, 13, 13, 5, "#0d6f8c", "#12a08f", .08, 0, 0).replace('class="f"', 'class="t"')
    # --t moves the whole film: it is only used to look at one image of it
    return f"""<defs>
<linearGradient id="body" x1=".8" y1="0" x2=".25" y2="1"><stop offset="0" stop-color="#2ff0bb"/><stop offset=".5" stop-color="#00b894"/><stop offset="1" stop-color="#07778a"/></linearGradient>
<linearGradient id="belly" x1=".9" y1="0" x2=".1" y2="1"><stop offset="0" stop-color="#d3f6e8"/><stop offset="1" stop-color="#8fe6cf"/></linearGradient>
<linearGradient id="throat" x1=".9" y1="0" x2=".2" y2="1"><stop offset="0" stop-color="#ff3d7f"/><stop offset=".6" stop-color="#ff5f6d"/><stop offset="1" stop-color="#ffa04d"/></linearGradient>
</defs>
<style>
.f,.t,.beat,.drift,.eye{{animation-iteration-count:infinite;animation-timing-function:cubic-bezier(.45,.05,.55,.95);animation-delay:calc(var(--d,0s) - 6s - var(--t,0s))}}
.f{{animation-name:flap;animation-duration:.56s}}
.beat{{animation-name:beat;animation-duration:.56s;--d:.05s}}
.drift{{animation-name:drift;animation-duration:5.6s;animation-timing-function:ease-in-out}}
.t{{animation-name:tail;animation-duration:2.8s}}
.eye{{animation-name:blink;animation-duration:4.480s;transform-origin:163px 79px}}
@keyframes flap{{0%,100%{{transform:rotate(var(--up))}}46%{{transform:rotate(var(--down))}}}}
@keyframes beat{{0%,100%{{transform:translateY(2.200px)}}50%{{transform:translateY(-2.200px)}}}}
@keyframes drift{{0%,100%{{transform:translate(0,3px) rotate(0deg)}}25%{{transform:translate(2px,-1px) rotate(-1.500deg)}}50%{{transform:translate(0,-4px) rotate(0deg)}}75%{{transform:translate(-2px,0) rotate(1.500deg)}}}}
@keyframes tail{{0%,100%{{transform:rotate(-4deg)}}50%{{transform:rotate(6deg)}}}}
@keyframes blink{{0%,94%,100%{{transform:scaleY(1)}}97%{{transform:scaleY(.08)}}}}
@media (prefers-reduced-motion:reduce){{.f,.t,.beat,.drift,.eye{{animation:none}}}}
</style>
<g class="drift"><g class="beat">{back}{tail}
<path d="M170 78C190 73 214 69 238 70.500 216 74 194 79 173 88z" fill="#2391a6"/>
<path d="M154 62C168 61 178 70 179 84 180 96 177 104 175 114 170 144 140 170 102 188 104 170 112 152 122 134 131 117 133 104 134 88 135 73 142 63 154 62z" fill="url(#body)"/>
<path d="M175.800 111C172.500 144 141 171.500 101.500 188.800 124 172 142 154 149 132 152 120 164 112 175 112z" fill="url(#belly)"/>
<path d="M178.500 86C182 103 176 122 156 131 147 121 148 105 158 96 164 91 171 88 178.500 86z" fill="url(#throat)"/>
{front}{cover}
<g class="eye"><circle cx="163" cy="79" r="5.600" fill="#04222b"/><circle cx="165" cy="77" r="1.900" fill="#fff"/></g><path d="M151 75q2.500-3.500 6-4" stroke="#eafff8" stroke-width="2.200" stroke-linecap="round" fill="none"/></g></g>"""
BIRD = bird()

# ------------------------------------------------------------------ the name, drawn with lines and circles
def word(x, y, r, w, color):
    """`colibri`, starting at x, sitting on the line y."""
    cy, top, out = y - r, y - r * 3.15, []
    dot = lambda cx: out.append(f'<circle cx="{cx:.1f}" cy="{y - r * 2.85:.1f}" r="{w * .62:.1f}" fill="#ff5c8a" stroke="none"/>')
    stem = lambda cx, a: out.append(f'<path d="M{cx:.1f} {a:.1f}V{y:.1f}"/>')
    gap = w + r * .62
    x += r
    dx, dy = r * cos(radians(48)), r * sin(radians(48))
    out.append(f'<path d="M{x + dx:.1f} {cy - dy:.1f}A{r} {r} 0 1 0 {x + dx:.1f} {cy + dy:.1f}"/>'); x += r * .72 + gap + r
    out.append(f'<circle cx="{x:.1f}" cy="{cy}" r="{r}"/>'); x += r + gap
    stem(x, top); x += gap
    stem(x, y - 2 * r); dot(x); x += gap
    stem(x, top); out.append(f'<circle cx="{x + r:.1f}" cy="{cy}" r="{r}"/>'); x += 2 * r + gap
    stem(x, y - 2 * r); out.append(f'<path d="M{x:.1f} {cy:.1f}A{r} {r} 0 0 1 {x + r * .82:.1f} {cy - r * .98:.1f}"/>'); x += r * .82 + gap
    stem(x, y - 2 * r); dot(x)
    return f'<g fill="none" stroke="{color}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round">{"".join(out)}</g>', x

def hero(t, c):
    name, end = word(0, 0, 30, 15, c["word"])
    total = 200 + 26 + end
    x = (960 - total) / 2
    body = f'<svg x="{x:.0f}" y="8" width="200" height="200" viewBox="0 0 240 240">{BIRD}</svg>'
    body += f'<g transform="translate({x + 226:.0f} 156)">{name}</g>'
    body += f'<text x="480" y="256" text-anchor="middle" font-family="{SANS}" font-size="25" font-weight="600" fill="{c["ink"]}">Easy to write. Fast to run.</text>'
    save(f"hero-{t}.svg", 960, 280, body, "Colibri. Easy to write. Fast to run.")

# ------------------------------------------------------------------ the code window
KEYS = {"thing", "func", "for", "in", "if", "else", "repeat", "to", "return", "while"}
def paint(line, c):
    import re
    out = []
    for m in re.finditer(r'"[^"]*"|\d+|\w+|\s+|.', line):
        w, nxt = m.group(), line[m.end():m.end() + 1]
        col = c["str"] if w[0] == '"' else c["num"] if w[0].isdigit() else c["key"] if w in KEYS else c["fn"] if nxt == "(" or w == "Player" else None
        if w[0] == '"' and "{" in w:
            for part in re.split(r"(\{[^}]*\})", w):
                out.append(f'<tspan fill="{c["ink"] if part[:1] == "{" else c["str"]}">{esc(part)}</tspan>')
        else:
            out.append(f'<tspan fill="{col}">{esc(w)}</tspan>' if col else esc(w))
    return "".join(out).replace("  ", "\u00a0\u00a0")  # normal spaces at the start are not shown

SHELL = [("$", "coli run game.coli"), ("", "Zoe has 70 HP"), ("", "Max has 100 HP"), ("", ""), ("$", "coli build game.coli")] + [
    ("+", s) for s in ("game-windows.exe", "game-linux", "game-linux-arm", "game-mac", "game-mac-intel")]

def code(t, c):
    src = open(os.path.join(here, "..", "examples", "game.coli")).read().rstrip().split("\n")
    h = 74 + len(src) * 25 + 18
    b = f'<rect x="1" y="1" width="958" height="{h - 2}" rx="14" fill="{c["card"]}" stroke="{c["edge"]}"/>'
    b += f'<path d="M1 45V15A14 14 0 0 1 15 1H945A14 14 0 0 1 959 15V45Z" fill="{c["bar"]}"/><path d="M1 45.500H959M560.500 45V{h - 1}" stroke="{c["edge"]}"/>'
    b += "".join(f'<circle cx="{24 + i * 20}" cy="23" r="6" fill="{k}"/>' for i, k in enumerate(("#ff5f57", "#febc2e", "#28c840")))
    b += f'<g font-family="{MONO}" font-size="13" fill="{c["soft"]}"><text x="92" y="28">game.coli</text><text x="584" y="28">terminal</text></g>'
    b += f'<g font-family="{MONO}" font-size="15.500" fill="{c["ink"]}">'
    for i, l in enumerate(src):
        y = 80 + i * 25
        b += f'<text x="40" y="{y}" text-anchor="end" font-size="12" fill="{c["com"]}" opacity=".7">{i + 1}</text><text x="58" y="{y}">{paint(l, c)}</text>'
    for i, (k, l) in enumerate(SHELL):
        y = 80 + i * 25
        if k == "$": b += f'<text x="584" y="{y}"><tspan fill="{c["a"]}" font-weight="700">$</tspan> {l}</text>'
        elif k == "+": b += f'<text x="584" y="{y}" fill="{c["soft"]}"><tspan fill="{c["a"]}">✓</tspan> {l}</text>'
        else: b += f'<text x="584" y="{y}">{l}</text>'
    save(f"code-{t}.svg", 960, h, b + "</g>", "A short Colibri program, its result, and the five programs made by coli build")

# ------------------------------------------------------------------ the speed chart
def speed(t, c):
    x0, x1, top, row = 210, 740, 92, 52
    h = top + row * len(SPEED) + 14
    k = (x1 - x0) / max(max(s[2], s[3]) for s in SPEED)
    b = f'<g font-family="{SANS}" font-size="14" fill="{c["ink"]}">'
    b += f'<text x="0" y="22" font-size="18" font-weight="600">Time to finish, in milliseconds</text><text x="0" y="46" fill="{c["soft"]}">Shorter is better</text>'
    for x, col, n in ((x0, c["a"], "Colibri"), (x0 + 92, c["b"], "Rust")):
        b += f'<rect x="{x}" y="58" width="12" height="12" rx="3" fill="{col}"/><text x="{x + 19}" y="69">{n}</text>'
    b += f'<text x="960" y="69" text-anchor="end" fill="{c["soft"]}">Python takes</text>'
    for i, (n, what, *v) in enumerate(SPEED):
        y = top + i * row
        b += f'<text x="0" y="{y + 15}" font-weight="600">{n}</text><text x="0" y="{y + 32}" font-size="12.500" fill="{c["soft"]}">{what}</text>'
        for j, col in ((0, c["a"]), (1, c["b"])):
            w, yy = v[j] * k, y + 3 + j * 16
            b += f'<path d="M{x0} {yy}h{w - 4:.1f}a4 4 0 0 1 4 4v6a4 4 0 0 1-4 4h-{w - 4:.1f}z" fill="{col}"/>'
            best = v[j] == min(v[:2])
            b += f'<text x="{x0 + w + 8:.1f}" y="{yy + 11.500}" font-size="12.500" font-weight="{600 if best else 400}" fill="{c["ink"] if best else c["soft"]}">{v[j] * 1000:.0f}</text>'
        b += f'<text x="960" y="{y + 23}" text-anchor="end" fill="{c["soft"]}">{v[2] / v[0]:.0f}× as long</text>'
    b += f'<path d="M{x0 - .5} {top - 4}V{h - 14}" stroke="{c["line"]}"/></g>'
    save(f"speed-{t}.svg", 960, h, b, "Time of seven programs in Colibri and Rust. The numbers are in the table below the picture.")

# ------------------------------------------------------------------ how it works
def how(t, c):
    b = f'<g font-family="{SANS}" font-size="15" fill="{c["ink"]}" text-anchor="middle">'
    def box(x, y, w, title, file="", main=False):
        nonlocal b
        b += f'<rect x="{x}" y="{y}" width="{w}" height="58" rx="12" fill="{c["bar"]}" stroke="{c["a"] if main else c["edge"]}" stroke-width="{2 if main else 1}"/>'
        b += f'<text x="{x + w / 2}" y="{y + (25 if file else 34)}" font-weight="600">{title}</text>'
        if file: b += f'<text x="{x + w / 2}" y="{y + 44}" font-size="12.500" font-family="{MONO}" fill="{c["soft"]}">{file}</text>'
    def arrow(path, x, y):
        nonlocal b
        b += f'<path d="{path}" fill="none" stroke="{c["soft"]}" stroke-width="1.500"/><path d="M{x} {y}l-7-4v8z" fill="{c["soft"]}"/>'
    xs = [(1, 104, "Your code", "game.coli"), (137, 118, "Read", "syntax.rs"), (287, 140, "Work out types", "check.rs"), (459, 118, "Write C", "gen.rs"), (609, 128, "Zig + LLVM", "optimize")]
    for i, (x, w, title, file) in enumerate(xs):
        box(x, 76, w, title, file, i == 0)
        if i: arrow(f"M{sum(xs[i - 1][:2]) + 6} 105H{x - 10}", x - 4, 105)
    box(459, 166, 118, "Memory, texts", "colibri.c")
    arrow("M583 195H588Q596 195 596 187V127Q596 119 600 119H601", 605, 119)
    for i, n in enumerate(("Windows", "Linux", "Mac")):
        y = 77 + (i - 1) * 74
        box(805, y - 1, 154, n)
        arrow("M743 105H795" if i == 1 else f"M743 105H762Q770 105 770 {105 - 8 * (1 - i)}V{y + 28 + 8 * (1 - i)}Q770 {y + 28} 778 {y + 28}H795", 801, y + 28)
    save(f"how-{t}.svg", 960, 226, b + "</g>", "Your code is read, its types are worked out, it becomes C, then Zig and LLVM make the Windows, Linux and Mac programs")

save("logo.svg", 240, 240, BIRD, "Colibri")
save("../editors/vscode/icon.svg", 240, 240, BIRD[:BIRD.index("<style>")] + BIRD[BIRD.index("</style>") + 8:], "Colibri")  # an icon must stay still
for t, c in THEMES.items():
    hero(t, c); code(t, c); speed(t, c); how(t, c)

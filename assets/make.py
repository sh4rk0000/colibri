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
    ("trees", "many small objects", 0.140, 0.092, 14.2),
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
BIRD = """<defs>
<linearGradient id="body" x1=".9" y1="0" x2=".2" y2="1"><stop offset="0" stop-color="#19e3b1"/><stop offset=".55" stop-color="#00b894"/><stop offset="1" stop-color="#067a8c"/></linearGradient>
<linearGradient id="wing" x1="1" y1="1" x2="0" y2="0"><stop offset="0" stop-color="#00a08a"/><stop offset="1" stop-color="#4fd8ff"/></linearGradient>
<linearGradient id="wing2" x1="1" y1="1" x2="0" y2="0"><stop offset="0" stop-color="#0c7f93"/><stop offset="1" stop-color="#3b8cff"/></linearGradient>
<linearGradient id="throat" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff5c8a"/><stop offset="1" stop-color="#ff8a3d"/></linearGradient>
</defs>
<style>
.w1,.w2{transform-origin:138px 104px;animation:flap .34s ease-in-out infinite alternate}
.w2{animation-delay:-.08s}
.bird{animation:hover 3.2s ease-in-out infinite alternate}
@keyframes flap{from{transform:rotate(-7deg)}to{transform:rotate(9deg)}}
@keyframes hover{from{transform:translateY(-3px)}to{transform:translateY(4px)}}
@media (prefers-reduced-motion:reduce){.w1,.w2,.bird{animation:none}}
</style>
<g class="bird">
<path class="w2" d="M142 98C128 58 104 26 66 6c-2 40 18 82 58 108z" fill="url(#wing2)"/>
<path d="M104 150C84 170 62 188 36 200c16 2 28 0 40-5-4 10-10 20-18 30 26-10 48-32 64-62z" fill="#067a8c"/>
<path d="M150 58c22-2 34 16 28 38-8 34-40 64-92 78 14-20 20-38 28-62 8-26 16-52 36-54z" fill="url(#body)"/>
<path d="M179 84c2 24-10 46-34 62-4-22 6-48 34-62z" fill="url(#throat)"/>
<path d="M170 66c22-6 44-13 66-22-18 16-38 28-59 38z" fill="#1f8a9e"/>
<path class="w1" d="M146 108C112 104 60 88 14 46c-2 40 48 86 110 84 12-2 20-10 22-22z" fill="url(#wing)"/>
<circle cx="160" cy="76" r="5" fill="#062b33"/><circle cx="161.600" cy="74.400" r="1.600" fill="#fff"/>
</g>"""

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

save("logo.svg", 240, 240, BIRD, "Colibri")
for t, c in THEMES.items():
    hero(t, c); code(t, c); speed(t, c)

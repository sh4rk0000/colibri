#!/usr/bin/env python3
"""Draws the pictures of the README. Run it after changing the numbers: python3 assets/make.py"""
import os
from math import cos, sin, pi, radians
here = os.path.dirname(os.path.abspath(__file__))
SANS = "-apple-system,BlinkMacSystemFont,'Segoe UI',Helvetica,Arial,sans-serif"
MONO = "ui-monospace,SFMono-Regular,'SF Mono',Menlo,Consolas,'Liberation Mono',monospace"

# name, what it measures, seconds for Colibri, Rust, Python (from bench/run.py on an Apple M4)
SPEED = [
    ("matrix", "decimals in lists", 0.053, 0.105, 13.9),
    ("sort", "5 million numbers", 0.057, 0.105, 2.9),
    ("fib", "function calls", 0.115, 0.168, 13.9),
    ("chains", "a map of numbers", 0.076, 0.105, 0.7),
    ("words", "texts and maps", 0.197, 0.270, 1.5),
    ("people", "sorting things", 0.041, 0.051, 1.3),
    ("letters", "a text, letter by letter", 0.134, 0.152, 4.8),
    ("sieve", "true/false list", 0.025, 0.027, 2.9),
    ("trees", "many small objects", 0.090, 0.090, 11.9),
    ("image", "lists of lists", 0.067, 0.059, 13.4),
    ("nbody", "decimals in things", 0.176, 0.123, 30.3),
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
def fan(x, y, a0, a1, length0, length1, w, n, c0, c1, bend):
    """The tail: blades from angle a0 to a1."""
    out = []
    for i in range(n):
        t = i / (n - 1)
        out.append(f'<path class="t" d="{feather(x, y, a0 + (a1 - a0) * t, length0 + (length1 - length0) * t, w, bend)}" fill="{mix(c0, c1, t)}"/>')
    return "".join(out[::-1])

# A wing is flat drawing (r along the arm, c towards the tail) that is bent, turned and seen in 3D.
def blade(r0, c0, angle, length, width, bend):
    """Control points of one feather. Angle 0 = along the arm, 90 = towards the tail."""
    a = radians(angle); ur, uc = cos(a), sin(a); vr, vc = -uc, ur
    def at(t, s):
        k = s + bend * length * t * t
        return (r0 + ur * length * t + vr * k, c0 + uc * length * t + vc * k)
    w = width / 2
    return [at(0, -w*.3), at(.3, -w), at(.72, -w*1.15), at(.96, -w*.3), at(1.01, 0), at(.955, w*.35), at(.8, w*1.1), at(.35, w), at(0, w*.3)]

def lerp(a, b, t): return a + (b - a) * t
def feathers(fold):
    """fold 0 = open, 1 = half closed (the way up)."""
    out = []
    n = 10
    for i in range(n):
        t = i / (n - 1)                       # 0 = tip feather, 1 = next to the body
        r0 = lerp(46, 4, t ** .9)
        ang = lerp(3, 82, t ** .92) + fold * lerp(9, 6, t)
        length = lerp(92, 42, t ** .6)
        out.append((blade(r0, lerp(0, 5, t), ang, length, lerp(19, 24, t), .10), t, "main"))
    for i in range(6):
        t = i / 5
        out.append((blade(lerp(38, 2, t), 0, lerp(6, 78, t) + fold * 6, lerp(46, 25, t), lerp(15, 18, t), .10), t, "cover"))
    arm = [(-6, 5), (4, -5), (26, -6), (50, -2), (54, 0), (50, 3), (36, 8), (12, 12), (-6, 5)]
    out.append((arm, 0, "arm"))
    return out

UP, DOWN = 78, -44          # how far the wing goes, degrees
AXIS = radians(20)          # the line the wings turn around, from the horizontal
YAW, PITCH = radians(20), radians(14)  # where we look from
def place(pt, phase, side, hinge, size):
    r, c = pt
    k = max(0, r) / 130
    p = 2 * pi * (phase - .085 * k ** 1.3)          # the tip is late
    phi = radians((UP + DOWN) / 2 + (UP - DOWN) / 2 * cos(p))
    twist = radians(14 + 26 * sin(p - .5) * (.35 + .65 * k)) # front edge down on the way down, up on the way back
    sweep = radians(16 + 10 * cos(p))
    # axes: f = towards the head, u = back of the bird, s = towards us
    S = (0, sin(phi), cos(phi)); N = (0, cos(phi), -sin(phi))
    span = (-sin(sweep), S[1] * cos(sweep), S[2] * cos(sweep))
    ch0 = (-cos(sweep), -S[1] * sin(sweep), -S[2] * sin(sweep))
    ch = tuple(cos(twist) * a + sin(twist) * b for a, b in zip(ch0, N))
    f, u, s = (r * a + c * b for a, b in zip(span, ch))
    s *= side
    # f/u on the screen, then the camera
    x = f * cos(AXIS) - u * sin(AXIS); y = f * sin(AXIS) + u * cos(AXIS)
    x, s = x * cos(YAW) - s * sin(YAW), s * cos(YAW) + x * sin(YAW)
    y = y * cos(PITCH) - s * sin(PITCH)
    return hinge[0] + x * size, hinge[1] - y * size
def path(pts):
    q = [f"{x:.1f} {y:.1f}" for x, y in pts]
    if len(q) == 9: return f"M{q[0]}C{q[1]} {q[2]} {q[3]}Q{q[4]} {q[5]}C{q[6]} {q[7]} {q[8]}Z"
WINGS = {"near": (1, (143, 116), 1.0, dict(main=("#35d6ff", "#00a58c"), cover=("#8df0ff", "#19cfa6"), arm=("#a8f5ff",) * 2)),
         "far": (-1, (151, 111), .94, dict(main=("#4a72ff", "#1b4fb8"), cover=("#6d90ff", "#2b62cf"), arm=("#7f9dff",) * 2))}
def frame(which, phase):
    side, hinge, size, col = WINGS[which]
    fold = max(0, sin(2 * pi * (phase - .5) )) # closes on the way up
    out = []
    for pts, t, kind in feathers(fold):
        out.append((path([place(p, phase, side, hinge, size) for p in pts]), mix(*col[kind], t), kind))
    main = [o for o in out if o[2] == "main"][::-1]; cov = [o for o in out if o[2] == "cover"][::-1]
    return main + cov + [o for o in out if o[2] == "arm"]

def ghost(which, phase):
    """The outline of the whole wing, for the blur of speed."""
    side, hinge, size, _ = WINGS[which]
    tips = [pts[4] for pts, t, kind in feathers(0) if kind == "main"]
    p = [place(q, phase, side, hinge, size) for q in [(0, 0), (50, -4)] + tips]
    mid = lambda a, b: f"{(a[0] + b[0]) / 2:.1f} {(a[1] + b[1]) / 2:.1f}"
    return f"M{mid(p[-1], p[0])}" + "".join(f"Q{x:.1f} {y:.1f} {mid((x, y), p[(i + 1) % len(p)])}" for i, (x, y) in enumerate(p)) + "Z"

BEAT, STEPS, STILL = .46, 16, .06   # seconds for one wingbeat, drawings in it, the moment shown when nothing moves
def wing(which, still):
    if still:
        return "<g>" + "".join(f'<path d="{d}" fill="{c}"/>' for d, c, _ in frame(which, STILL)) + "</g>"
    film = lambda ds: f'<animate attributeName="d" dur="{BEAT}s" repeatCount="indefinite" values="{";".join(ds)}"/>'
    shots = [frame(which, i / STEPS) for i in range(STEPS + 1)]
    out = ""
    for late, seen in ((.10, .10), (.05, .18)):
        ds = [ghost(which, i / STEPS - late) for i in range(STEPS + 1)]
        out += f'<path d="{ds[0]}" fill="{shots[0][-2][1]}" opacity="{seen}">{film(ds)}</path>'
    for f in zip(*shots):
        out += f'<path d="{f[0][0]}" fill="{f[0][1]}">{film([x[0] for x in f])}</path>'
    return f'<g class="moves">{out}</g><g class="still">{wing(which, True)}</g>'

def bird(still=False):
    back, front = wing("far", still), wing("near", still)
    tail = fan(110, 178, 208, 250, 58, 50, 13, 5, "#0d6f8c", "#12a08f", .08)
    style = "" if still else f"""<style>
.still{{display:none}}
.t,.beat,.drift,.eye{{animation:tail 2.8s ease-in-out infinite}}
.t{{transform-origin:110px 178px}}
.beat{{animation:beat {BEAT}s ease-in-out infinite}}
.drift{{animation:drift 5.6s ease-in-out infinite}}
.eye{{animation:blink 4.5s ease-in-out infinite;transform-origin:163px 79px}}
@keyframes beat{{0%,100%{{transform:translateY(2.5px)}}50%{{transform:translateY(-2.5px)}}}}
@keyframes drift{{0%,100%{{transform:translate(0,3px)}}25%{{transform:translate(2px,-1px)}}50%{{transform:translate(0,-4px)}}75%{{transform:translate(-2px,0)}}}}
@keyframes tail{{0%,100%{{transform:rotate(-4deg)}}50%{{transform:rotate(6deg)}}}}
@keyframes blink{{0%,94%,100%{{transform:scaleY(1)}}97%{{transform:scaleY(.08)}}}}
@media (prefers-reduced-motion:reduce){{.moves{{display:none}}.still{{display:inline}}.t,.beat,.drift,.eye{{animation:none}}}}
</style>"""
    return f"""<defs>
<linearGradient id="body" x1=".8" y1="0" x2=".25" y2="1"><stop offset="0" stop-color="#2ff0bb"/><stop offset=".5" stop-color="#00b894"/><stop offset="1" stop-color="#07778a"/></linearGradient>
<linearGradient id="belly" x1=".9" y1="0" x2=".1" y2="1"><stop offset="0" stop-color="#d3f6e8"/><stop offset="1" stop-color="#8fe6cf"/></linearGradient>
<linearGradient id="throat" x1=".9" y1="0" x2=".2" y2="1"><stop offset="0" stop-color="#ff3d7f"/><stop offset=".6" stop-color="#ff5f6d"/><stop offset="1" stop-color="#ffa04d"/></linearGradient>
</defs>
{style}
<g class="drift"><g class="beat">{back}{tail}
<path d="M170 78C190 73 214 69 238 70.500 216 74 194 79 173 88z" fill="#2391a6"/>
<path d="M154 62C168 61 178 70 179 84 180 96 177 104 175 114 170 144 140 170 102 188 104 170 112 152 122 134 131 117 133 104 134 88 135 73 142 63 154 62z" fill="url(#body)"/>
<path d="M175.800 111C172.500 144 141 171.500 101.500 188.800 124 172 142 154 149 132 152 120 164 112 175 112z" fill="url(#belly)"/>
<path d="M178.500 86C182 103 176 122 156 131 147 121 148 105 158 96 164 91 171 88 178.500 86z" fill="url(#throat)"/>
{front}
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
KEYS = {"import", "thing", "func", "for", "in", "if", "else", "repeat", "to", "return", "while"}
def paint(line, c):
    import re
    out = []
    for m in re.finditer(r'"[^"]*"|\d+|\w+|\s+|.', line):
        w, nxt = m.group(), line[m.end():m.end() + 1]
        col = c["str"] if w[0] == '"' else c["num"] if w[0].isdigit() else c["key"] if w in KEYS else c["fn"] if nxt == "(" else None
        if w[0] == '"' and "{" in w:
            for part in re.split(r"(\{[^}]*\})", w):
                out.append(f'<tspan fill="{c["ink"] if part[:1] == "{" else c["str"]}">{esc(part)}</tspan>')
        else:
            out.append(f'<tspan fill="{col}">{esc(w)}</tspan>' if col else esc(w))
    return "".join(out).replace("  ", "\u00a0\u00a0")  # normal spaces at the start are not shown

SHELL = [("$", "curl localhost:8000/blog"), ("", '{"visits": 1}'), ("$", "curl localhost:8000/blog"), ("", '{"visits": 2}'), ("", ""), ("$", "coli build visits.coli")] + [
    ("+", s) for s in ("visits-windows.exe", "visits-linux", "visits-linux-arm", "visits-mac", "visits-mac-intel")]

def code(t, c):
    src = open(os.path.join(here, "..", "examples", "visits.coli")).read().rstrip().split("\n")[1:] # without its first comment
    h = 74 + len(src) * 25 + 18
    b = f'<rect x="1" y="1" width="958" height="{h - 2}" rx="14" fill="{c["card"]}" stroke="{c["edge"]}"/>'
    b += f'<path d="M1 45V15A14 14 0 0 1 15 1H945A14 14 0 0 1 959 15V45Z" fill="{c["bar"]}"/><path d="M1 45.500H959M560.500 45V{h - 1}" stroke="{c["edge"]}"/>'
    b += "".join(f'<circle cx="{24 + i * 20}" cy="23" r="6" fill="{k}"/>' for i, k in enumerate(("#ff5f57", "#febc2e", "#28c840")))
    b += f'<g font-family="{MONO}" font-size="13" fill="{c["soft"]}"><text x="92" y="28">visits.coli</text><text x="584" y="28">terminal</text></g>'
    b += f'<g font-family="{MONO}" font-size="15.500" fill="{c["ink"]}">'
    for i, l in enumerate(src):
        y = 80 + i * 25
        b += f'<text x="40" y="{y}" text-anchor="end" font-size="12" fill="{c["com"]}" opacity=".7">{i + 1}</text><text x="58" y="{y}">{paint(l, c)}</text>'
    for i, (k, l) in enumerate(SHELL):
        y = 80 + i * 25
        if k == "$": b += f'<text x="584" y="{y}"><tspan fill="{c["a"]}" font-weight="700">$</tspan> {l}</text>'
        elif k == "+": b += f'<text x="584" y="{y}" fill="{c["soft"]}"><tspan fill="{c["a"]}">✓</tspan> {l}</text>'
        else: b += f'<text x="584" y="{y}">{esc(l)}</text>'
    save(f"code-{t}.svg", 960, h, b + "</g>", "A web server of ten lines, its answers, and the five programs made by coli build")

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
    save(f"speed-{t}.svg", 960, h, b, "Time of eleven programs in Colibri and Rust. The numbers are in the table below the picture.")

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
    xs = [(1, 104, "Your code", "app.coli"), (137, 118, "Read", "syntax.rs"), (287, 140, "Work out types", "check.rs"), (459, 118, "Write C", "gen.rs"), (609, 128, "Zig + LLVM", "optimize")]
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
save("../editors/vscode/icon.svg", 240, 240, bird(still=True), "Colibri")  # an icon must stay still
for t, c in THEMES.items():
    hero(t, c); code(t, c); speed(t, c); how(t, c)

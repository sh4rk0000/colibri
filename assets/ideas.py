#!/usr/bin/env python3
"""Makes the pictures of the ready projects of Blockibri, in blocks/js/projects.js: really runs each
program, and keeps what it draws at one moment, or what it shows. Run it after changing blocks/start:
cargo build --release && python3 assets/ideas.py   (needs a C compiler named cc, not on Windows)
With --check it changes nothing, and fails when the pictures of the page are not those of today."""
import os, re, subprocess, sys, tempfile
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
page = os.path.join(root, "blocks/js/projects.js")

# the image to keep, what the user does (see play_open in included/game.c), and the luck: the first
# number for which these texts are in the picture
GAMES = {
    "flower": (12, "", {}),
    "fruits": (560, "", {"en": ["Score: 3", "Lives: 2"], "fr": ["Score : 3", "Vies : 2"]}),
    "race": (96, "", {}),
    "calculator": (9, "\n4 click 52 180", {"en": ["= 17"], "fr": ["= 17"]}),
    "music": (3, "", {}),
}
# the answers, and the luck in the same way
TEXTS = {
    "hello": ({"en": ["Zoe", "cat"], "fr": ["Zoé", "chat"]}, {}),
    "guess": ({"en": ["10", "15", "12"], "fr": ["10", "15", "12"]}, {"en": ["Higher!", "Lower!", "Yes!"], "fr": ["C'est plus", "C'est moins", "Oui"]}),
    "quiz": ({"en": ["Jupiter", "8", "honey"], "fr": ["Jupiter", "8", "du miel"]}, {}),
}

# each drawing says what it is; colors are read by the program itself
SAYS = {
    "game_open(Text *title, int64_t w, int64_t h, uint8_t follow, int line) {": 'fprintf(saying, "\\nopen %d %d", (int)w, (int)h);',
    "game_clear(Text *paint, int line) {": 'fprintf(saying, "\\nclear %06x", (unsigned)game_paint(paint, line).rgb);',
    "game_rect(double x, double y, double w, double h, Text *paint, double round, int line) {": 'fprintf(saying, "\\nrect %06x %d %.1f %.1f %.1f %.1f %.1f", (unsigned)game_paint(paint, line).rgb, game_paint(paint, line).a, x, y, w, h, round);',
    "game_circle(double x, double y, double r, Text *paint, int line) {": 'fprintf(saying, "\\ncircle %06x %d %.1f %.1f %.1f", (unsigned)game_paint(paint, line).rgb, game_paint(paint, line).a, x, y, r);',
    "game_line(double ax, double ay, double bx, double by, Text *paint, double thick, int line) {": 'fprintf(saying, "\\nline %06x %d %.1f %.1f %.1f %.1f %.1f", (unsigned)game_paint(paint, line).rgb, game_paint(paint, line).a, ax, ay, bx, by, thick);',
    "game_text(Text *t, double x, double y, Text *paint, double size, int line) {": 'fprintf(saying, "\\ntext %06x %d %.1f %.1f %.1f %.1f %.*s", (unsigned)game_paint(paint, line).rgb, game_paint(paint, line).a, x, y, size, game_text_width(t, size, line), (int)t->len, t->data);',
    "game_running(double rest, int line) {": 'fprintf(saying, "\\nimage"); fflush(saying);',
}

def program(id, language, folder):
    file = os.path.join(root, "blocks/start", language, id + ".coli")
    c = subprocess.run([os.path.join(root, "target/release/coli"), "c", file], capture_output=True, text=True, check=True).stdout
    luck = re.search(r"rng_start\(seed \^ [^;]*;", c).group(0)
    c = c.replace(luck, "rng_start((uint64_t)atoi(getenv(\"LUCK\")));")
    if id in GAMES:
        for head, say in SAYS.items():
            found = re.search(r"\nstatic \w+ " + re.escape(head) + r"(?!;)", c)
            c = c[:found.end()] + "\n    " + say + c[found.end():]
        c = "#define saying stderr\n" + c
    out = os.path.join(folder, f"{id}-{language}")
    open(out + ".c", "w").write(c)
    subprocess.run(["cc", "-std=gnu11", "-O1", "-w", "-fno-strict-aliasing", out + ".c", "-o", out, "-lm"], check=True)
    return out

def lucky(run, wanted):
    for luck in range(1, 300):
        got = run(luck)
        at = 0
        for w in wanted:
            at = got.find(w, at) + 1
            if not at: break
        else: return got
    raise SystemExit(f"no luck with {wanted}")

def esc(s): return s.replace("&", "&amp;").replace("<", "&lt;")
def short(v): return f"{float(v):.1f}".removesuffix(".0")
def paint(rgb, a="255", name="fill"):
    if rgb[::2] == rgb[1::2]: rgb = rgb[::2]
    return f'{name}="#{rgb}"' + ("" if a == "255" else f' opacity="{int(a) / 255:.2f}"')

def drawing(id, language, folder):
    image, user, wanted = GAMES[id]
    out = program(id, language, folder)
    play = out + ".txt"
    open(play, "w").write(str(image) + user + "\n")
    env = {**os.environ, "COLIBRI_NO_WINDOW": play, "COLIBRI_LANG": "en"}
    run = lambda luck: subprocess.run([out], env={**env, "LUCK": str(luck)}, capture_output=True, text=True, stdin=subprocess.DEVNULL).stderr.split("\nimage")[-2]
    size = subprocess.run([out], env={**env, "LUCK": "1"}, capture_output=True, text=True).stderr
    w, h = re.search(r"\nopen (\d+) (\d+)", size).groups()
    svg = ""
    for l in lucky(run, wanted.get(language, [])).split("\n"):
        what, *v = l.split(" ")
        if what == "clear": svg = f'<path d="M0 0h{w}v{h}H0z" {paint(v[0])}/>'
        if what == "rect":
            x, y, a, b, r = map(short, v[2:7])
            svg += f'<rect x="{x}" y="{y}" width="{a}" height="{b}"' + (f' rx="{r}"' if r != "0" else "") + f" {paint(v[0], v[1])}/>"
        if what == "circle": svg += f'<circle cx="{short(v[2])}" cy="{short(v[3])}" r="{short(v[4])}" {paint(v[0], v[1])}/>'
        if what == "line": svg += f'<path d="M{short(v[2])} {short(v[3])}L{short(v[4])} {short(v[5])}" stroke-width="{short(v[6])}" stroke-linecap="round" {paint(v[0], v[1], "stroke")}/>'
        if what == "text" and " ".join(v[6:]).strip():
            x, y, s, wide = map(float, v[2:6])
            svg += f'<text x="{short(x + s / 17)}" y="{short(y + s * .82)}" font-size="{short(s)}" textLength="{short(wide)}" {paint(v[0], v[1])}>{esc(" ".join(v[6:]))}</text>'
    return [int(w), int(h), svg]

def js(v):
    if isinstance(v, list): return "[" + ", ".join(map(js, v)) + "]"
    if isinstance(v, int): return str(v)
    quote = "'" if '"' in v else '"' # the drawings have their own quotes
    assert quote not in v
    return quote + v.replace("\n", "\\n").replace("\1", "\\x01").replace("\2", "\\x02") + quote

def talk(id, language, folder):
    answers, wanted = TEXTS[id][0][language], TEXTS[id][1].get(language, [])
    out = program(id, language, folder)
    def run(luck):
        # one answer after the other: what was shown before each one is known
        shown, before = [], ""
        for n in range(len(answers) + 1):
            now = subprocess.run([out], env={**os.environ, "LUCK": str(luck), "COLIBRI_LANG": "en"}, input="".join(a + "\n" for a in answers[:n]), capture_output=True, text=True).stdout
            shown.append(now[len(before):])
            before = now
        return "".join(s + (f"\1{answers[i]}\2\n" if i < len(answers) else "") for i, s in enumerate(shown))
    return lucky(run, wanted).rstrip("\n")

lines = []
with tempfile.TemporaryDirectory() as folder:
    for id in ["hello", "guess", "flower", "fruits", "race", "quiz", "calculator", "music"]:
        make = drawing if id in GAMES else talk
        en, fr = make(id, "en", folder), make(id, "fr", folder)
        lines.append(f"  {id}: {{ en: {js(en)}{'' if fr == en else ', fr: ' + js(fr)} }},\n")
print(sum(map(len, lines)), "letters")
if __name__ == "__main__":
    text = open(page, encoding="utf-8").read()
    head, rest = text.split("const PICTURES = {\n", 1)
    if "--check" in sys.argv:
        # another computer can find another last digit for a sine
        number = r"-?\d+(?:\.\d+)?|(?<=[ \"LM])\.\d+"
        old, new = rest[:rest.index("};")], "".join(lines)
        near = lambda a, b: abs(float(a) - float(b)) < 0.25
        x, y = re.findall(number, old), re.findall(number, new)
        if re.sub(number, "0", old) != re.sub(number, "0", new) or not all(map(near, x, y)):
            sys.exit("The pictures of the ideas are old. Make them again: python3 assets/ideas.py")
        sys.exit()
    open(page, "w", encoding="utf-8").write(head + "const PICTURES = {\n" + "".join(lines) + rest[rest.index("};"):])

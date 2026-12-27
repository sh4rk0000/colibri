#!/usr/bin/env python3
"""Hunts for crashes. tests/fuzz.py [rounds] [seed] [web] [step]
1. breaks good programs at random: the compiler must never crash, and what it accepts must compile
   (`coli tidy` must not crash either, nor change what they do)
2. writes random programs in Colibri and in Python: both must print the same thing
   (with `web`, also as a web page that waits at random places and cleans its memory all the time,
   with `step`, also line by line, forwards and backwards)"""
import atexit, glob, os, random, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
here = os.path.dirname(os.path.abspath(__file__))
coli = os.path.join(here, "..", "target", "release", "coli")
rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 300
seed = int(sys.argv[2]) if len(sys.argv) > 2 else random.randrange(10**9)
print("seed", seed)
os.environ["COLIBRI_LANG"] = "en"
tmp = tempfile.mkdtemp()
atexit.register(shutil.rmtree, tmp, ignore_errors=True)
# a cache of its own, whose programs are forgotten at the end
cache = os.environ["COLIBRI_CACHE"] = os.path.abspath(os.path.join(here, "..", "target", "tmp", "fuzz"))
atexit.register(shutil.rmtree, os.path.join(cache, "run"), ignore_errors=True)
subprocess.run([coli, "run", os.path.join(here, "ok", "try.coli")], capture_output=True)  # the first one is slow
# what the programs import and use
for d in ("../packages", "ok/packages", "ok/parts"): shutil.copytree(os.path.join(here, d), os.path.join(tmp, os.path.basename(d)), dirs_exist_ok=True)
bad = 0

def report(kind, src, info):
    global bad
    bad += 1
    f = os.path.join(tmp, f"bad{bad}.coli")
    open(f, "w").write(src)
    print(f"!! {kind}: {f}\n{info[:600]}")

sources = [open(f).read() for f in glob.glob(here + "/ok/**/*.coli", recursive=True) + glob.glob(here + "/../packages/*/*.coli")] + open(here + "/errors.txt").read().split("===\n")
words = re.compile(r"\w+|\s+|[^\w\s]")
pool = [w for s in sources for w in words.findall(s) if w.strip()]

def shape(s): return [not l.strip() for l in s.rstrip().split("\n")]  # the same lines at the same places

def mutate(i):
    r = random.Random(seed * 1000003 + i)
    s = r.choice(sources)
    lines = s.split("\n")
    if len(lines) > 30 and r.random() < .2:  # a random piece
        a = r.randrange(len(lines) - 20)
        s = "\n".join(lines[a:a + r.randrange(5, 40)])
    t = words.findall(s)
    for _ in range(r.choice([1, 1, 1, 2, 4])):
        if not t: break
        k = r.randrange(len(t))
        c = r.randrange(5)
        if c == 0: del t[k]
        elif c == 1: t[k] = r.choice(pool)
        elif c == 2: t.insert(k, r.choice(pool))
        elif c == 3: t[k], t[r.randrange(len(t))] = t[r.randrange(len(t))], t[k]
        else: t.insert(k, r.choice(["\n", "    ", "{", "\"", "é", "\\", "(", "0", "\t"]))
    if r.random() < .3:  # other spaces everywhere
        t = [r.choice(["", " ", " ", "  ", "   ", "\t"]) if w.isspace() and "\n" not in w and r.random() < .3 else w for w in t]
    src = "".join(t)
    f = mine = os.path.join(tmp, f"m{i}.coli")
    open(f, "w").write(src)
    if r.random() < .3:  # broken inside an import
        open(os.path.join(tmp, f"i{i}.coli"), "w").write(f"import m{i}\nimport units\n" + r.choice(["", f"print(m{i}.x)\n", f"m{i}.made()\n", f"print(m{i}.area(3), units.unit)\n"]))
        f = os.path.join(tmp, f"i{i}.coli")
    p = subprocess.run([coli, "c", f], capture_output=True, timeout=60)
    if p.returncode not in (0, 1): return ("compiler crash", src, p.stderr.decode(errors="replace"))
    if p.returncode == 0:
        q = subprocess.run(["clang", "-std=gnu11", "-w", "-fsyntax-only", "-x", "c", "-"], input=p.stdout, capture_output=True)
        if q.returncode: return ("bad C", src, q.stderr.decode())
    t = subprocess.run([coli, "tidy", mine], capture_output=True, timeout=60)
    if t.returncode not in (0, 1) or b"bug" in t.stderr: return ("tidy", src, t.stderr.decode(errors="replace"))
    if t.returncode == 0:
        if subprocess.run([coli, "tidy", "--check", mine], capture_output=True).returncode: return ("tidy twice", src, "")
        new = open(mine).read()
        if p.returncode == 0 and shape(new) == shape(src) and subprocess.run([coli, "c", f], capture_output=True).stdout != p.stdout:
            return ("tidy changes the program", src, new)
    if p.returncode == 0: return "ok"
    os.remove(f)

EDGE = ["9223372036854775807", "(-9223372036854775807)", "4611686018427387904", "(-4611686018427387904)", "3037000500", "1000000000000000000"]
class Gen:
    """The same random program in both languages (numbers, decimals, texts, lists, lists of lists, things, small things, functions)."""
    def __init__(self, r):
        self.r = r; self.n = 0; self.loops = 0; self.calls = True
        self.vars = {"int": ["i0", "gi"], "dec": ["d0", "gd"], "text": ["t0"], "list": ["l0", "l1", "gl"], "grid": ["g0", "gg"], "thing": ["p0", "p1", "gp"], "fun": ["fv", "gv"], "vec": ["v0", "v1", "gw"]}
        self.wild = r.random() < .5  # two names for the thing in the field `way`
        self.most = r.choice([28, 34, 34, 60])  # some programs are mostly about small things
    def list(self):
        r = self.r
        if r.random() < .15: return f"{r.choice(self.vars['thing'])}.items"
        if r.random() < .1: return self.row()
        return r.choice(self.vars["list"])
    def row(self):
        g = self.r.choice(self.vars["grid"])
        return f"{g}[{self.int(0)} % len({g})]"
    def int(self, d):
        r = self.r
        if d == 0 or r.random() < .2: return r.choice(self.vars["int"] + [str(r.randrange(-20, 100))])
        c = r.randrange(14)
        a, b = self.int(d - 1), self.int(d - 1)
        if c == 9: return f"({a} if {self.bool(0)} else {b})"
        if c == 10: return f"{r.choice(self.vars['thing'])}.a"
        if c == 11 and self.calls: return r.choice([f"rec({a} % 9)", f"bump({a})", f"grow({self.list()}, {a} % 50)", f"peek({self.list()}, {a})", f"{r.choice(self.vars['thing'])}.hit({a} % 90)", f"{r.choice(self.vars['thing'])}.count({a} % 5)"])
        if c == 13 and self.calls: return f"{self.fun()}({a})" if r.random() < .7 else f"use({self.fun()}, {a})"
        if c in (12, 13): return r.choice(EDGE) if r.random() < .15 else f"({a} // {b})" if r.random() < .1 else f"max({a}, {b})"
        if c < 3: return f"({a} {r.choice('+-*')} {b})"
        if c == 3: return f"({a} // {r.choice([-7, -2, -1, 3, 5])})"
        if c == 4: return f"({a} % {r.choice([-7, 3, 10, 256])})"
        if c == 5: return f"len({r.choice(self.vars['text'] + [self.list()])})"
        if c == 6: return f"min({a}, {b})"
        if c == 7: return f"abs({a})"
        l = self.list()
        return f"{l}[{a} % len({l})]" if "(" not in l else a
    def fun(self):
        """A function that takes and gives a whole number"""
        r = self.r
        p = r.choice(self.vars["thing"])
        if self.calls and r.random() < .3: return f"fs[{self.int(0)} % len(fs)]"
        return r.choice(["neg", "bump", "small", f"{p}.act", f"{p}.hit", *self.vars["fun"], *self.vars["fun"]])
    def match(self, d, ind):
        """match in Colibri, if elif else in Python"""
        r = self.r; pad = "    " * ind
        self.n += 1; m = f"m{self.n}"
        k = r.choice(["int", "int", "text", "dec"])
        what = {"int": lambda: r.choice([f"{self.int(1)} % 12", self.int(1)]), "text": lambda: self.text(1), "dec": lambda: self.dec(1)}[k]()
        out = [(pad + f"match {what}", pad + f"{m} = {what}")]
        seen = set()
        for i in range(r.randrange(1, 6)):
            values, tests = [], []
            for _ in range(r.choice([1, 1, 2, 3])):
                c = r.randrange(6)
                if k == "text":
                    v = r.choice(LETTERS) if c else self.still(self.text, 1)
                    if v in seen: continue
                    seen.add(v)
                elif c < 2:  # what is entirely above is refused
                    a = r.randrange(-8, 12); z = a + r.randrange(1, 6)
                    if all(x in seen for x in range(a, z + 1)): continue
                    seen.update(range(a, z + 1))
                    values.append(f"{a} to {z}"); tests.append(f"({a} <= {m} and {m} <= {z})")
                    continue
                elif c < 5:
                    v = r.randrange(-8, 12)
                    if v in seen: continue
                    seen.add(v)
                else: v = self.still(self.int, 1); v = f"({v}) + 0"
                values.append(str(v)); tests.append(f"{m} == {v}")
            if not values: continue
            out.append((pad + "    " + ", ".join(values), pad + ("elif " if len(out) > 1 else "if ") + " or ".join(tests) + ":"))
            body = self.block(max(d - 1, 0), ind + 1)
            if self.loops and r.random() < .2: body.append((pad + "    " + r.choice(["break", "continue"]),) * 2)
            out += [("    " + a, b) for a, b in body]
        if len(out) == 1: return []
        if r.random() < .6:
            out.append((pad + "    else", pad + "else:"))
            out += [("    " + a, b) for a, b in self.block(max(d - 1, 0), ind + 1)]
        return out
    def dec(self, d):
        r = self.r
        if d == 0 or r.random() < .2: return r.choice(self.vars["dec"] + [str(r.randrange(-50, 50) / 4)])
        if r.random() < .3: return f"({self.int(d - 1)} / {r.choice([2, 4, -8])})"
        if r.random() < .1: return f"({self.dec(d - 1)} % {r.choice([7.0, -3.0, 2.5])})"
        if r.random() < .1: return f"{r.choice(self.vars['thing'])}.c"
        if r.random() < .2: return self.number()
        if r.random() < .1 and self.calls: return f"([half, neg][{self.int(0)} % 2]({self.int(d - 1)}) + 0.0)"
        return f"({self.dec(d - 1)} {r.choice('+-*')} {self.dec(d - 1) if r.random() < .5 else self.int(d - 1)})"
    def vec(self, d):
        """A small thing: often a new one that nobody else knows"""
        r = self.r
        c = r.randrange(12) if d else 8
        if c == 0: return f"V({self.dec(d - 1)}, {self.dec(0)})"
        if c == 1: return f"{self.vec(d - 1)}.plus({self.vec(d - 1)})"
        if c == 2: return f"{self.vec(d - 1)}.times({self.dec(0)})"
        if c == 3: return f"({self.vec(d - 1)} if {self.bool(0)} else {self.vec(d - 1)})"
        if c == 4: return f"mid({self.vec(d - 1)}, {self.vec(d - 1)})"
        if c == 5: return f"away({self.int(0)} % 5, {self.vec(d - 1)})"
        if c == 6 and self.calls: return f"{self.vec(d - 1)}.turn()"
        if c == 7: return f"vl[{self.int(0)} % len(vl)]"
        if c == 9: return r.choice(['vm["a"]', f'vm.get("c", {self.vec(d - 1)})'])
        if c == 10: return f"[mid, first][{self.int(0)} % 2]({self.vec(d - 1)}, {self.vec(d - 1)})"
        if c == 11: return f"[{self.vec(d - 1)}.plus, {self.vec(d - 1)}.plus][{self.int(0)} % 2]({self.vec(d - 1)})"
        return r.choice(self.vars["vec"] * 2 + [f"{r.choice(self.vars['thing'])}.{'way' if self.wild and r.random() < .3 else 'at'}"])
    def seen(self):
        """A thing of which only a number is read"""
        r = self.r
        return f"{r.choice(self.vars['thing'])}.way" if r.random() < .3 else self.vec(r.randrange(3))
    def number(self):
        """What functions do with small things, while they change the fields where these are"""
        r = self.r
        p = r.choice(self.vars["thing"])
        v = f"{r.choice([p, p, r.choice(self.vars['thing'])])}.way" if r.random() < .5 else self.vec(1)
        if not self.calls or r.random() < .4: return f"{self.seen()}.{r.choice('xy')}"
        return r.choice([f"{p}.jump({v})", f"{p}.deep({v})", f"{p}.move({v})", f"{v}.over({p}.jump({v}), {p}.way)", f"{v}.push({p})", f"keep({self.vec(1)})", f"{v}.over({p}.move({v}), {v})"])
    def new(self):
        r = self.r
        return r.choice([f"V({self.dec(1)}, {self.dec(0)})", f"{self.seen()}.plus({self.seen()})", f"{self.seen()}.times({self.dec(0)})", f"new({self.dec(1)})", f"away({self.int(0)} % 5, new({self.dec(0)}))"])
    def small(self, both):
        """A line about small things"""
        r = self.r
        c = r.randrange(18)
        p = r.choice(self.vars["thing"]); v = r.choice([x for x in self.vars["vec"] if not x.startswith("it")])
        if c < 2: both(f"{v} = {self.vec(2)}")
        elif c == 2:
            self.n += 1; n = f"v{self.n}x"
            both(f"{n} = {self.new()}"); self.vars["vec"].append(n)
        elif c == 3: both(f"{v} = {self.new()}")
        elif c == 4: both(f"{p}.way = {self.new()}")
        elif c == 5: both(f"{p}.{'way' if self.wild else 'at'} = {self.vec(2)}")
        elif c == 6: both(f"{r.choice([v, p + '.at', p + '.way'])}.{r.choice('xy')} = {self.dec(1)} % 100.0")
        elif c == 7: both(f"{r.choice([v, p + '.at', p + '.way'])}.x += {self.still(self.dec, 0)}")
        elif c == 8:
            w = r.choice(self.vars["vec"]); both(f"{v}, {w} = {self.vec(1)}, {self.vec(1)}")
        elif c == 9: both(f"vl[{self.int(0)} % len(vl)] = {self.vec(1)}")
        elif c == 10: return f"vl.{r.choice(['add', 'sort_by', 'only', 'pop'])}"
        elif c == 12: both(r.choice([f"{p}.way = V({p}.way.y, {p}.way.x)", f"{p}.way.x, {p}.way.y = {p}.way.y, {p}.way.x"]))
        elif c == 13:
            q = r.choice(self.vars["thing"]); both(f"{p}.at, {q}.{'way' if self.wild else 'at'} = {q}.{'way' if self.wild else 'at'}, {p}.at")
        elif c == 14: both(f'vm["{r.choice("ab")}"] = {self.vec(1)}')
        elif c in (15, 16, 17): return ["parallel", "try", "tall"][c - 15]
        else: both(f"{p}.at, {p}.way = {self.new()}, {self.new()}")
    def bool(self, d):
        r = self.r
        if r.random() < .04: return f"({self.vec(1)} {r.choice(['==', '!='])} {self.vec(1)})"
        c = r.randrange(7)
        if r.random() < .04: return f"({self.fun()} {r.choice(['==', '!='])} {self.fun()})"
        op = r.choice(["<", "<=", "==", "!=", ">", ">="])
        if c == 0 and d: return f"({self.bool(d - 1)} {r.choice(['and', 'or'])} not {self.bool(d - 1)})"
        if c == 1: return f"({self.text(d)} {op} {self.text(d)})"
        if c == 2: return f"({self.int(d)} in {self.list()})"
        if c == 3: return f"({self.dec(d)} {op} {self.int(d)})"
        if c == 4: return r.choice([f"({self.text(0)} {op} {r.choice(LETTERS)})", f"({r.choice(LETTERS)} {op} {self.text(0)})", f"({self.text(0)} in \"0123héabc\")"])
        if c == 5: return f"({r.choice(self.vars['int'])} {op} {r.choice(EDGE)})"
        return f"({self.int(d)} {op} {self.int(d)})"
    def text(self, d):
        r = self.r
        if d == 0 or r.random() < .3: return r.choice(self.vars["text"] + ['"é"', '"abc"', '"x🐦y"', '""', '"b"'])
        if r.random() < .2: return f"{self.text(d - 1)}.replace(\"a\", {self.text(0)})"
        return f"({self.text(d - 1)} + {self.text(d - 1)})"
    def still(self, f, *a):
        """An expression that changes nothing: `x += f()` doesn't read x at the same moment in both languages."""
        self.calls = False; s = f(*a); self.calls = True
        return s
    def loop(self, d, ind, a, b, names, first=()):
        """The inside of a loop, with the names that only live there."""
        pad = "    " * (ind + 1)
        out = [(a, b)] + [(pad + x,) * 2 for x in first]
        for k, v in names: self.vars[k].append(v)
        self.loops += 1
        out += self.block(d - 1, ind + 1)
        if self.r.random() < .15:
            t = self.bool(0); w = self.r.choice(["break", "continue"])
            at = self.r.choice([len(out), 1 + len(first)])
            out[at:at] = [(pad + f"if {t}", pad + f"if {t}:"), (pad + "    " + w,) * 2]
        self.loops -= 1
        for k, v in names: self.vars[k].remove(v)
        return out
    def place(self, v):
        """list[v], list[v + 1]... in the ways that the compiler knows, sometimes outside of the list"""
        r = self.r
        k = r.choice([0, 0, 0, 1, -1, 2])
        at = f"{v} + {k}" if k > 0 else f"{v} - {-k}" if k < 0 else v
        return at, k
    def counted(self, d, ind):
        """for ... to ... (step ...), over the places of a list or of a list of lists"""
        r = self.r; pad = "    " * ind
        self.n += 1; v = f"it{self.n}"
        c = r.randrange(6)
        if c == 0:
            g = r.choice(self.vars["grid"]); w = v + "x"; k = r.choice([0, 0, 1, -1])
            y = f"{v} + {k}" if k > 0 else f"{v} - {-k}" if k < 0 else v
            n = r.choice([f"len({g}[{v}]) - 1", "2", f"min(len({g}[{v}]), len({g}[({y}) % len({g})])) - 1"])
            x = r.choice(self.vars["int"])
            out = [(pad + f"for {v} in {max(0, -k)} to len({g}) - 1 - {max(0, k)}", pad + f"for {v} in range({max(0, -k)}, len({g}) - {max(0, k)}):")]
            out += [("    " + a, "    " + b) for a, b in self.loop(min(d, 1), ind, pad + f"for {w} in 0 to {n}", pad + f"for {w} in range(0, {n} + 1):", [("int", v), ("int", w)],
                [r.choice([f"{g}[{v}][{w}] = ({g}[{v}][{w}] + {g}[{y}][{w}] * 3) % 1009", f"{x} += {g}[{y}][{w}]", f"{x} += 1", f"{x} -= {g}[{v}][{w}] % 7"])])]
            return out
        l = self.list() if r.random() < .3 else r.choice(self.vars["list"])
        if "(" in l: l = "l0"
        at, k = self.place(v)
        s = r.choice([1, 1, 1, 2, 3, 7])
        n = f"len({l}) - 1 - {max(0, k)}" if r.random() < .9 else f"len({l})"
        if c == 1: a, z, s = n, max(0, -k), -s
        elif c == 2: a, z = r.choice(["i0", "gi", "9223372036854775800", "(-9223372036854775800)"]), self.still(self.int, 1); at = None
        elif c == 3: a, z, at = r.randrange(-3, 5), r.randrange(-3, 9), None
        else: a, z = max(0, -k), n
        if c == 2: z = f"{a} + {r.randrange(8)}"; s = r.choice([1, 2])
        first = []
        x = r.choice(self.vars["int"])
        if at:
            first = [r.choice([f"{l}[{at}] = ({l}[{at}] * 3 + {x}) % 1009", f"{x} += {l}[{at}]", f"{x} += (1 if {l}[{at}] > 20 else 0)"])]
        elif r.random() < .5: first = [f"{x} {r.choice(['+=', '-='])} {r.choice([1, 3, v])}"]
        step = "" if s == 1 and r.random() < .8 else f" step {s}"
        return self.loop(d, ind, pad + f"for {v} in {a} to {z}{step}", pad + f"for {v} in upto({a}, {z}{', ' + str(s) if step else ''}):", [("int", v)], first)
    def block(self, d, ind):
        r, out = self.r, []
        pad = "    " * ind
        both = lambda s: out.append((pad + s,) * 2)
        if ind and r.random() < .04: return [(pad + "pass",) * 2]
        saved = {k: list(v) for k, v in self.vars.items()}
        for _ in range(r.randrange(2, 6)):
            c = r.randrange(self.most)
            if c < 4:
                k = r.choice(["int", "dec", "text"])
                e = {"int": self.int, "dec": self.dec, "text": self.text}[k](2)
                if k == "int" and r.random() < .95: e = f"(({e}) % 100003)"
                if k == "dec": e = f"(({e}) % 1000.0)"
                if k == "text": e = f"cut({e})"
                if r.random() < .5: v = r.choice(self.vars[k])
                else: self.n += 1; v = f"{k[0]}{self.n}"
                if v.startswith("it"): continue
                both(f"{v} = {e}")
                if v not in self.vars[k]: self.vars[k].append(v)
            elif c == 4:
                l = self.list(); e = self.int(2)
                out.append((pad + f"{l}.add({e} % 1000)", pad + f"{l}.append({e} % 1000)"))
            elif c == 5:
                l = r.choice(self.vars["list"]); a = self.int(1); e = self.int(1)
                both(f"{l}[{a} % len({l})] = {e} % 1000")
            elif c == 6:
                l = self.list(); w = r.choice(["sort()", "reverse()", "pop()", "insert(0, 7)"])
                if w == "pop()": out.append((pad + f"if len({l}) > 1", pad + f"if len({l}) > 1:")); both(f"    {l}.pop()")
                else: both(f"{l}.{w}")
            elif c == 12:
                l = r.choice(self.vars["list"]); self.n += 1; v = f"it{self.n}"
                self.vars["int"].append(v)
                both(f"{l} = [{self.still(self.int, 1)} % 1000 for {v} in {l} if {self.bool(0)}] + [{r.randrange(9)}]")
                self.vars["int"].remove(v)
            elif c == 13 and d:
                out.append((pad + "try", pad + "try:")); out += self.block(d - 1, ind + 1)
                x, y = r.choice(self.vars["int"]), self.int(1)
                if not x.startswith("it"): out.append((pad + "    " + f"{x} = 1000 // ({y} % 3)",) * 2)
                out += self.block(d - 1, ind + 1)
                out.append((pad + "catch", pad + "except Exception:")); out += self.block(d - 1, ind + 1)
            elif c in (7, 8) and d:
                b = self.bool(1)
                out.append((pad + f"if {b}", pad + f"if {b}:")); out += self.block(d - 1, ind + 1)
                out.append((pad + "else", pad + "else:")); out += self.block(d - 1, ind + 1)
            elif c in (9, 10, 14, 15) and d and self.loops < 3: out += self.counted(d, ind)
            elif c == 16 and d and self.loops < 3:
                self.n += 1; w = f"it{self.n}"; l = r.choice(self.vars["list"]); x = r.choice(self.vars["int"])
                both(f"{w} = 0")
                t = f"{w} < len({l}) and {w} < 25"
                self.vars["int"].append(w)
                out += self.loop(d, ind, pad + f"while {t}", pad + f"while {t}:", [], [f"{w} += {r.choice([1, 1, 2])}", f"{x} = ({x} + {l}[{w} - 1]) % 5003" if not x.startswith("it") else "gi = 1"])
                self.vars["int"].remove(w)
            elif c == 17 and d and self.loops < 3:
                self.n += 1; v = f"it{self.n}"; x = r.choice([x for x in self.vars["int"] if not x.startswith("it")])
                k = r.randrange(4)
                if k == 0:
                    n = r.randrange(6)
                    out += self.loop(d, ind, pad + f"repeat {n}", pad + f"for {v} in range({n}):", [], [f"{x} += {r.choice([1, 2, 5])}"])
                elif k == 1:
                    t = r.choice(self.vars["text"])
                    out += self.loop(d, ind, pad + f"for {v} in {t}", pad + f"for {v} in {t}:", [("text", v)], [f"{x} += (1 if {v} in \"aé0\" else 0)"])
                elif k == 2:
                    l = self.list()
                    out += self.loop(d, ind, pad + f"for {v}, {v}b in {l}[0 to 9]", pad + f"for {v}, {v}b in enumerate({l}[0:10]):", [("int", v), ("int", v + "b")], [f"{x} += {r.choice(['1', v, v + 'b'])}"])
                else:
                    l = r.choice(self.vars["list"])
                    # `for` over the list itself, that only its own lines can change
                    out.append((pad + f"for {v} in {l}", pad + f"for {v} in {l}:"))
                    both(f"    {x} += {r.choice(['1', '3', v])}"); both(f"    gd = (gd + {v}) % 100.0")
            elif c == 18:
                k = r.choice(["list", "grid", "thing"]); a, b = r.choice(self.vars[k]), r.choice(self.vars[k])
                both(f"{a} = {b}")  # two names for the same one
            elif c == 19:
                g = r.choice(self.vars["grid"]); both(f"{g}[{self.still(self.int, 1)} % len({g})] = {r.choice(self.vars['list'])}")
            elif c == 20:
                p = r.choice(self.vars["thing"])
                both(r.choice([f"{p}.a = {self.int(1)} % 1000", f"{p}.a += {self.still(self.int, 0)}", f"{p}.c = {self.dec(1)} % 100.0", f"{p}.items = {r.choice(self.vars['list'])}", f"{r.choice(self.vars['list'])} = {p}.items"]))
            elif c == 24 and d: out += self.match(d, ind)
            elif c == 25: both(f"{r.choice(self.vars['fun'] + ['fs[' + self.still(self.int, 1) + ' % len(fs)]', r.choice(self.vars['thing']) + '.act'])} = {self.fun()}")
            elif c == 26:
                l = r.choice(self.vars["list"]); f = r.choice(["neg", "small", "half"])
                out.append((pad + f"{l}.sort_by({f})", pad + f"{l}.sort(key={f})"))
            elif c == 27: both("pass" if r.random() < .3 else f"print({self.vec(2)})")
            elif c > 27 and r.random() < .3: out.append((pad + f"print({(e := self.number())})", pad + f"print(dec({e}))"))
            elif c > 27:
                w = self.small(both)
                if not w: continue
                self.n += 1; n = f"it{self.n}"
                if w == "vl.add": e = self.vec(1); out.append((pad + f"vl = vl[0 to 20] + [{e}]", pad + f"vl = vl[0:21] + [{e}]"))
                elif w == "vl.sort_by": out.append((pad + 'vl.sort_by("x")', pad + "vl.sort(key=lambda v: v.x)"))
                elif w == "tall": out.append((pad + "vl.sort_by(tall)", pad + "vl.sort(key=tall)"))
                elif w == "parallel":
                    e = f"[made({n}, {self.vec(0)}.plus({self.vec(0)})) for {n} in "  # `mid` can change what it gets
                    out.append((pad + f"vl = parallel {e}1 to 4]", pad + f"vl = {e}range(1, 5)]"))
                elif w == "try":
                    p = r.choice(self.vars["thing"]); x = r.choice([f"{p}.way", f"{p}.at", "v0"])
                    out.append((pad + "try", pad + "try:")); both(f"    {x} = {self.new()}"); both(f"    {x} = risky({self.int(0)}, {p}, {self.vec(1)})")
                    out.append((pad + "catch", pad + "except Exception:")); both(f"    {x} = {x}.plus({p}.way)")
                elif w == "vl.pop":
                    out.append((pad + f"for {n} in vl", pad + f"for {n} in vl:"))
                    both(f"    {n}.y = ({n}.x + 1.5) % 100.0")
                    if r.random() < .3: both(f"    {n} = {n}.times(2)"); both(f"    {n}.x = 1.5")
                    if r.random() < .5: both(f"    {n}.x = {n}.plus({r.choice(self.vars['thing'])}.way).x")
                else:
                    self.vars["vec"].append(n); a, b = self.still(self.vec, 1), self.bool(0); self.vars["vec"].remove(n)
                    both(f"vl = [{a} for {n} in vl if {b}] + [{self.new()}]")
            elif c == 21:
                x = r.choice(self.vars["int"])
                if not x.startswith("it"): both(f"{x} {r.choice(['+=', '-=', '*='])} {self.still(self.int, 1)}")
            else:
                k = r.choice(["int", "text", "dec"])
                e = {"int": self.int, "dec": self.dec, "text": self.text}[k](2)
                p = {"int": "{}", "text": "{}", "dec": "dec({})"}[k].format(e)
                out.append((pad + f"print({e})", pad + f"print({p})"))
        both("print(i0, gi)")
        for k in saved: self.vars[k] = saved[k] if ind else self.vars[k]
        return out

LETTERS = ['"a"', '"b"', '"é"', '"abc"', '""', '"x"', '"héllo"']
SMALL = ("""thing V
    x = 0.0
    y = 0.0
    func plus(b)
        return V((x + b.x) % 1000.0, (y + b.y) % 1000.0)
    func times(k)
        return V(x * k % 1000.0, y * k % 1000.0)
    func turn()
        x, y = y, (x + 1) % 1000.0
        return TURN
    func over(n, b)
        return (x + n * 2 + b.y) % 1000.0
    func push(p)
        p.way = V(y, 1)
        return x + p.way.x
func mid(a, b)
    MID
func away(n, v)
    if n == 0
        return LAST
    return away(n - 1, v.plus(V(n, 1)))
func new(n)
    m = V(n, 2)
    m.y += n
    return m
func first(a, b)
    return a
func tall(v)
    return v.times(-1).y
func made(n, v)
    p = P()
    p.at = v.plus(V(n, 1))
    p.move(p.at)
    p.way = V(p.way.y, p.jump(p.way))
    return p.way.plus(p.at)
func risky(n, p, v)
    m = v.plus(V(1, n))
    p.way = m.times(2)
    p.at = V(10 // (n % 3), 1)
    return LAST
func keep(v)
    global gw
    KEEP
    return v.x
""", """class V:
    def __init__(self, x=0.0, y=0.0): self.x, self.y = float(x), float(y)
    def __repr__(self): return "V(x=%s, y=%s)" % (dec(self.x), dec(self.y))
    def plus(self, b): return V((self.x + b.x) % 1000.0, (self.y + b.y) % 1000.0)
    def times(self, k): return V(self.x * k % 1000.0, self.y * k % 1000.0)
    def turn(self):
        self.x, self.y = self.y, (self.x + 1) % 1000.0
        return TURN
    def over(self, n, b): return (self.x + n * 2 + b.y) % 1000.0
    def push(self, p):
        p.way = V(self.y, 1)
        return self.x + p.way.x
def mid(a, b):
    MID
def away(n, v):
    if n == 0:
        return LAST
    return away(n - 1, v.plus(V(n, 1)))
def new(n):
    m = V(n, 2)
    m.y += n
    return m
def first(a, b): return a
def tall(v): return v.times(-1).y
def made(n, v):
    p = P()
    p.at = v.plus(V(n, 1))
    p.move(p.at)
    p.way = V(p.way.y, p.jump(p.way))
    return p.way.plus(p.at)
def risky(n, p, v):
    m = v.plus(V(1, n))
    p.way = m.times(2)
    p.at = V(10 // (n % 3), 1)
    return LAST
def keep(v):
    global gw
    KEEP
    return v.x
""")
def small(r):
    """Things with two numbers, and functions that give a new one, or one that somebody knows."""
    a, b = SMALL
    turn, last = r.choice(["self", "V(x, y)"]), r.choice(["v", "v.times(2)", "V(v.y, v.x)"])
    mid = r.choice(["m = a.plus(b)\n    m.x += 1\n    return m", "return a.times(0.5).plus(b)", "m = a\n    m = m.plus(b)\n    a.x = 1.0\n    return m", "m = V(1, 1)\n    n = m\n    m = a.plus(m)\n    n.x = b.x\n    return m.plus(n)", "return a if a.x < b.x else b", "a = a.plus(b)\n    a.x = 5.0\n    return a", "return b", "m = a.plus(b)\n    m = V(m.y, m.x)\n    a.y = m.x\n    return m"])
    keep = r.choice(["gw = v", "gw = v.times(1)", "gw = V(v.y, gw.x)", "gw.x = v.y"])
    for k, v in (("LAST", last), ("MID", mid), ("KEEP", keep)): a, b = a.replace(k, v), b.replace(k, v)
    return a.replace("TURN", turn), b.replace("TURN", turn.replace("(x, y)", "(self.x, self.y)"))
def functions(r):
    """Functions that read and change the main variables, lists and things, or call themselves."""
    k, a, b, m = r.randrange(1, 4), r.randrange(1, 3), r.randrange(1, 3), r.choice([97, 1009, 9223372036854775807])
    op, start = r.choice("+-*"), r.choice(["n", "n + 1", "2", "n * n - 1"])
    text = f"""func cut(t)
    return t[0 to 40]
func rec(n)
    if n < {k}
        return {start}
    return (rec(n - {a}) {op} rec(n - {b})) % {m}
func bump(n)
    global gi
    gi = (gi + n) % {r.choice([100, 65536, 9223372036854775807])}
    return {r.choice(["gi", "n % 7", "len(gl)"])}
func grow(l, n)
    if len(l) > {r.randrange(1, 6)}
        l.{r.choice(["pop()", "reverse()", "remove(l[0])"])}
    else
        l.add(n)
    return len(l)
func peek(l, n)
    total = 0
    for x in l
        total += {r.choice(["1", "x", "x % 10"])}
    return total + l[n % len(l)]
func neg(n)
    return {r.choice(["-(n % 1000)", "n % 1000 - 7", "n // 3 % 50"])}
func small(n)
    return rec(n % 9)
func half(n)
    return n % 1000 / 2
func use(f, n)
    return f(n) {r.choice(["+ 1", "+ f(1)", "- n"])}
thing P
    a = {r.randrange(9)}
    act = {r.choice(["neg", "bump", "small"])}
    c = 1.5
    items = [1, 2, 3]
    at = V(1, 2)
    way = V(3, 4)
    func move(v)
        at = at.plus(v)
        {r.choice(["way = way.plus(v).times(0.5)", "way = V(v.y, way.x)", "way.x = v.y"])}
        return {r.choice(["at.x", "way.y", "v.x"])}
    func jump(v)
        way = {r.choice(["V(v.y, v.x)", "new(v.x)", "v.plus(way)"])}
        return v.x + way.x
    func deep(v)
        return jump(v) - v.y
    func hit(n)
        a = (a + n) % 1000
        {r.choice(["items.add(n)", "c = c / 2", "items = [n, a]"])}
        return a
    func count(n)
        total = 0
        for i in 0 to len(items) - 1
            if items[i] > n
                total += 1
            a = (a + items[i]) % 5000
        return total + a
"""
    python = []
    for line in text.split("\n"):  # the same in Python
        if line.startswith("thing"): line = "class P:\n    def __init__(self): self.a, self.c, self.items, self.act, self.at, self.way = %s, 1.5, [1, 2, 3], %s, V(1, 2), V(3, 4)" % (re.search(r"    a = (\d)", text)[1], re.search(r"    act = (\w+)", text)[1])
        elif re.match(r"    (a|c|items|act|at|way) = (\d|\[1|\w+$|V)", line): continue
        elif line.startswith("    func"): line = re.sub(r"func (\w+)\(", r"def \1(self, ", line) + ":"
        elif line.startswith("        ") and python and "self" in "".join(python): line = line.replace("jump(", "self.jump("); line = re.sub(r"\b(?<!\.)(a|c|items|at|way)\b", r"self.\1", line)
        line = re.sub(r"^func", "def", line).replace(" to 40", ":41").replace(".add(", ".append(")
        line = re.sub(r"for i in 0 to (.*) - 1$", r"for i in range(0, \1)", line)
        if re.match(r"(def |  *(if|else|for)\b)", line) and not line.endswith(":"): line += ":"
        python.append(line)
    a, b = small(r)
    return a + text, b + "\n".join(python)

PYTHON = """import sys, ast, operator
sys.stdout.reconfigure(encoding="utf-8")
def dec(d): return str(int(d)) if d == int(d) and abs(d) < 1e15 else "%.15g" % d
def fits(v): # whole numbers have 64 bits
    if type(v) is int and not -2**63 <= v < 2**63: raise OverflowError
    return v
def sum(l):
    n = 0
    for x in l: n = fits(n + x)
    return n
def upto(a, z, s=0):
    if not s and z == 2**63 - 1: raise OverflowError
    return range(a, z - 1 if s < 0 else z + 1, s or 1)
def same(a, b): return (float(a), float(b)) if float in (type(a), type(b)) else (a, b)
class Like(ast.NodeTransformer):
    def call(self, f, *a): return ast.Call(ast.Name(f, ast.Load()), list(a), [])
    def visit_BinOp(self, e):
        self.generic_visit(e)
        if isinstance(e.op, ast.Div): return ast.BinOp(self.call("float", e.left), e.op, self.call("float", e.right))
        return self.call("fits", e)
    def visit_UnaryOp(self, e):
        self.generic_visit(e)
        return self.call("fits", e) if isinstance(e.op, ast.USub) else e
    def visit_Call(self, e):
        self.generic_visit(e)
        return self.call("fits", e) if isinstance(e.func, ast.Name) and e.func.id == "abs" else e
    def visit_Compare(self, e):
        self.generic_visit(e)
        if isinstance(e.ops[0], (ast.In, ast.NotIn)): return e
        names = {ast.Lt: "lt", ast.LtE: "le", ast.Gt: "gt", ast.GtE: "ge", ast.Eq: "eq", ast.NotEq: "ne"}
        f = ast.Attribute(ast.Name("operator", ast.Load()), names[type(e.ops[0])], ast.Load())
        return ast.Call(f, [ast.Starred(self.call("same", e.left, e.comparators[0]), ast.Load())], [])
    def visit_AugAssign(self, s):
        old = ast.parse(ast.unparse(s.target), mode="eval").body
        return self.visit(ast.Assign([s.target], ast.BinOp(old, s.op, s.value)))
exec(compile(ast.fix_missing_locations(Like().visit(ast.parse(PROGRAM))), "program", "exec"))
"""
START = "i0 = 3\nd0 = 1.5\nt0 = \"héllo\"\nl0 = [4, 8, 15, 16]\nl1 = [23, 42]\ng0 = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]\np0 = P()\np1 = P()\nfv = neg\nv0 = V(1, 2)\nv1 = V()\nvl = [V(1, 1), v0]\n"
MAIN = "gi = 5\ngd = 0.5\ngl = [3, 1, 2]\ngg = [[60, 70, 80, 90], [1, 2, 3, 4]]\ngp = P()\ngw = V(3, 4)\nvm = {\"a\": V(5, 6), \"b\": V()}\ngv = small\nfs = [neg, bump, small]\n"
JSC = "/System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc"
engine = None if "web" not in sys.argv else [JSC, here + "/page.js", "--"] if os.path.exists(JSC) else ["node", here + "/page.js"]
def in_page(f, src, r, want):
    lines, fields, matches = [], False, []
    for l in src.split("\n"):
        word = l.split("(")[0].split()[:1]
        fields = word == ["thing"] or (fields and l.startswith("    ") and "func" not in word)
        far = len(l) - len(l.lstrip())
        while matches and far <= matches[-1]: matches.pop()
        value = matches and far == matches[-1] + 4  # of a match, a line can't come before
        if word == ["match"]: matches.append(far)
        if word and not value and word[0] not in ("else", "elif", "catch", "func", "thing", "global") and not fields and r.random() < .15: lines.append(l[:len(l) - len(l.lstrip())] + "wait(0)")
        lines.append(l)
    src = "\n".join(lines)
    open(f + "w.coli", "w").write(src)
    p = subprocess.run([coli, "build", "--web", f + "w.coli"], capture_output=True, env=dict(os.environ, COLIBRI_CFLAGS=r.choice(["", "-DGC_TORTURE"])))
    if p.returncode: return ("no web page", src, p.stderr.decode())
    got = subprocess.run(engine + [f + "w.html", "0"], capture_output=True, timeout=60).stdout
    if want.strip() != re.sub(rb"^ERROR .*\n+", b"", got).strip(): return ("different in a web page", src, got.decode()[-600:])
if "step" in sys.argv: import steps
def line_by_line(f, src, r, want, stopped):
    moves = lambda: r.choice(["next", "next", "stepIn", "stepIn", "stepIn", "stepOut", "stepBack", "reverseContinue" if r.random() < .05 else "next"])
    for choose in (lambda: "continue", moves):
        try: shown, problem = steps.editor(coli, f + ".coli", choose)
        except AssertionError as e: return ("broken steps", src, str(e))
        if shown.encode() != want or (problem is not None) != stopped: return ("different line by line", src, f"{problem}\n{shown[-500:]}")
    keys = "".join(r.choice(["\n", "i", "i", "o", "b", f"{r.randint(1, 60)}\n"]) for _ in range(60))
    for k in ("gbbbiiiq", keys + "gbq"):
        code, _, says = steps.keyboard(coli, f + ".coli", k)
        if code or says: return ("broken keys", src, says)
def compare(i):
    r = random.Random(seed * 7919 + i)
    body = Gen(r).block(3, 0) + [("print(i0, gi, t0, l0, l1, gl, len(l0), g0, gg, p0.a, gp.a, p1.items, v0, v1, gw, vm[\"a\"], vm[\"b\"], vl, p0.at, p0.way, p1.way, gp.at)",) * 2]
    head = functions(r)
    a, b = (START + "\n".join(x[k] for x in body) + "\n" for k in (0, 1))
    if r.random() < .5:  # the variables of a function are not kept like those of the main program
        inside = lambda s: "    global gi, gd, gl, gg, gp, gv, gw\n" + "".join(f"    {l}\n" for l in s.split("\n"))
        a, b = f"func main()\n{inside(a)}main()\n", f"def main():\n{inside(b)}main()\n"
    a = head[0] + MAIN + a
    b = "PROGRAM = " + ascii(head[1] + "\n" + MAIN + b) + "\n" + PYTHON
    f = os.path.join(tmp, f"g{i}")
    open(f + ".coli", "w").write(a); open(f + ".py", "w").write(b)
    env = dict(os.environ, COLIBRI_CFLAGS=r.choice(["", "-DGC_TORTURE=7 -fsanitize=undefined -fno-sanitize-recover=all"]))
    try:
        q = subprocess.run([sys.executable, f + ".py"], capture_output=True, timeout=10)
        p = subprocess.run([coli, "run", f + ".coli"], capture_output=True, timeout=60, env=env)
    except subprocess.TimeoutExpired as e:
        return ("too slow", a, "") if coli in e.cmd else None
    if q.returncode and not re.search(rb"\n(IndexError|OverflowError|ZeroDivisionError)", q.stderr): return ("python refuses", b, q.stderr.decode()[-600:])
    # when Python stops on a mistake, Colibri must stop at the same place
    if p.stdout != q.stdout or p.returncode != q.returncode:
        x, y = p.stdout.decode().split("\n"), q.stdout.decode().split("\n")
        diff = next((f"line {n}: {u!r} instead of {v!r}" for n, (u, v) in enumerate(zip(x, y)) if u != v), "")
        return ("different from python", a, p.stderr.decode() + diff + q.stderr.decode()[-200:])
    if "step" in sys.argv and (wrong := line_by_line(f, a, r, q.stdout, q.returncode != 0)): return wrong
    if engine and (wrong := in_page(f, a, r, q.stdout)): return wrong
    return "ok" if not q.returncode else "stopped"

with ThreadPoolExecutor(3 if engine or "step" in sys.argv else os.cpu_count()) as ex:
    for name, f, n in (("broken programs", mutate, rounds * 10), ("programs compared with python", compare, rounds)):
        good = 0
        for x in ex.map(f, range(n)):
            if isinstance(x, tuple): report(*x)
            elif x: good += 1
        print(f"{name}: {n} tried, {good} compiled and correct")
sys.exit(1 if bad else 0)

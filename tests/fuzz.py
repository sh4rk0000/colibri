#!/usr/bin/env python3
"""Hunts for crashes. tests/fuzz.py [rounds] [seed]
1. breaks good programs at random: the compiler must never crash, and what it accepts must compile
   (`coli tidy` must not crash either, nor change what they do)
2. writes random programs in Colibri and in Python: both must print the same thing"""
import glob, os, random, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
here = os.path.dirname(os.path.abspath(__file__))
coli = os.path.join(here, "..", "target", "release", "coli")
rounds = int(sys.argv[1]) if len(sys.argv) > 1 else 300
seed = int(sys.argv[2]) if len(sys.argv) > 2 else random.randrange(10**9)
print("seed", seed)
tmp = tempfile.mkdtemp()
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
        if p.returncode == 0 and new.count("\n") == src.count("\n") and subprocess.run([coli, "c", f], capture_output=True).stdout != p.stdout:
            return ("tidy changes the program", src, new)
    if p.returncode == 0: return "ok"
    os.remove(f)

class Gen:
    """The same random program in both languages (whole numbers, decimals, texts, lists)."""
    def __init__(self, r): self.r = r; self.vars = {"int": ["i0"], "dec": ["d0"], "text": ["t0"], "list": ["l0"]}; self.n = 0
    def int(self, d):
        r = self.r
        if d == 0 or r.random() < .2: return r.choice(self.vars["int"] + [str(r.randrange(-20, 100))])
        c = r.randrange(10)
        a, b = self.int(d - 1), self.int(d - 1)
        if c == 9: return f"({a} if {self.bool(0)} else {b})"
        if c < 3: return f"({a} {r.choice('+-*')} {b})"
        if c == 3: return f"({a} // {r.choice([-7, -2, 3, 5])})"
        if c == 4: return f"({a} % {r.choice([-7, 3, 10])})"
        if c == 5: return f"len({r.choice(self.vars['text'] + self.vars['list'])})"
        if c == 6: return f"min({a}, {b})"
        if c == 7: return f"abs({a})"
        l = r.choice(self.vars["list"])
        return f"{l}[{a} % len({l})]"
    def dec(self, d):
        r = self.r
        if d == 0 or r.random() < .2: return r.choice(self.vars["dec"] + [str(r.randrange(-50, 50) / 4)])
        if r.random() < .3: return f"({self.int(d - 1)} / {r.choice([2, 4, -8])})"
        return f"({self.dec(d - 1)} {r.choice('+-*')} {self.dec(d - 1) if r.random() < .5 else self.int(d - 1)})"
    def bool(self, d):
        r = self.r
        c = r.randrange(5)
        op = r.choice(["<", "<=", "==", "!=", ">", ">="])
        if c == 0 and d: return f"({self.bool(d - 1)} {r.choice(['and', 'or'])} not {self.bool(d - 1)})"
        if c == 1: return f"({self.text(d)} {op} {self.text(d)})"
        if c == 2: return f"({self.int(d)} in {r.choice(self.vars['list'])})"
        if c == 3: return f"({self.dec(d)} {op} {self.int(d)})"
        return f"({self.int(d)} {op} {self.int(d)})"
    def text(self, d):
        r = self.r
        if d == 0 or r.random() < .3: return r.choice(self.vars["text"] + ['"é"', '"abc"', '"x🐦y"', '""'])
        if r.random() < .2: return f"{self.text(d - 1)}.replace(\"a\", {self.text(0)})"
        return f"({self.text(d - 1)} + {self.text(d - 1)})"
    def block(self, d, ind):
        r, out = self.r, []
        pad = "    " * ind
        saved = {k: list(v) for k, v in self.vars.items()}
        for _ in range(r.randrange(2, 6)):
            c = r.randrange(14)
            if c < 4:
                k = r.choice(["int", "dec", "text"])
                e = {"int": self.int, "dec": self.dec, "text": self.text}[k](2)
                if k == "int": e = f"(({e}) % 100003)"
                if k == "dec": e = f"(({e}) % 1000.0)"
                if k == "text": e = f"cut({e})"
                if r.random() < .5: v = r.choice(self.vars[k])
                else: self.n += 1; v = f"{k[0]}{self.n}"
                if v[0] == "i" and v.startswith("it"): continue
                out.append((pad + f"{v} = {e}",) * 2)
                if v not in self.vars[k]: self.vars[k].append(v)
            elif c == 4:
                l = r.choice(self.vars["list"]); e = self.int(2)
                out.append((pad + f"{l}.add({e} % 1000)", pad + f"{l}.append({e} % 1000)"))
            elif c == 5:
                l = r.choice(self.vars["list"]); a = self.int(1); e = self.int(1)
                out.append((pad + f"{l}[{a} % len({l})] = {e} % 1000",) * 2)
            elif c == 6:
                l = r.choice(self.vars["list"])
                out.append((pad + f"{l}.sort()",) * 2)
            elif c == 12:
                l = r.choice(self.vars["list"]); self.n += 1; v = f"it{self.n}"
                self.vars["int"].append(v)
                out.append((pad + f"{l} = [{self.int(1)} % 1000 for {v} in {l} if {self.bool(0)}] + [{r.randrange(9)}]",) * 2)
                self.vars["int"].remove(v)
            elif c == 13 and d:
                out.append((pad + "try", pad + "try:")); out += self.block(d - 1, ind + 1)
                x, y = r.choice(self.vars["int"]), self.int(1)
                out.append((pad + "    " + f"{x} = 1000 // ({y} % 3)",) * 2); out += self.block(d - 1, ind + 1)
                out.append((pad + "catch", pad + "except Exception:")); out += self.block(d - 1, ind + 1)
            elif c in (7, 8) and d:
                b = self.bool(1)
                out.append((pad + f"if {b}", pad + f"if {b}:")); out += self.block(d - 1, ind + 1)
                out.append((pad + "else", pad + "else:")); out += self.block(d - 1, ind + 1)
            elif c in (9, 10) and d:
                self.n += 1; v = f"it{self.n}"
                if r.random() < .5:
                    l = r.choice(self.vars["list"])
                    k = r.choice([0, 0, 1, -1])
                    out.append((pad + f"for {v} in {max(0, -k)} to len({l}) - 1 - {max(0, k)}", pad + f"for {v} in range({max(0, -k)}, len({l}) - {max(0, k)}):"))
                    s = f"{l}[{v}" + (f" + {k}]" if k > 0 else f" - {-k}]" if k < 0 else "]")
                    x = r.choice(self.vars["int"])
                    out.append((pad + "    " + f"{s} = ({s} * 3 + {x}) % 1009",) * 2)
                else:
                    a, b = r.randrange(-3, 5), r.randrange(-3, 9)
                    out.append((pad + f"for {v} in {a} to {b}", pad + f"for {v} in range({a}, {b} + 1):"))
                self.vars["int"].append(v); out += self.block(d - 1, ind + 1); self.vars["int"].remove(v)
            else:
                k = r.choice(["int", "text", "dec"])
                e = {"int": self.int, "dec": self.dec, "text": self.text}[k](2)
                p = {"int": "{}", "text": "{}", "dec": "dec({})"}[k].format(e)
                out.append((pad + f"print({e})", pad + f"print({p})"))
        out.append((pad + "print(i0)",) * 2)
        for k in saved: self.vars[k] = saved[k] if ind else self.vars[k]
        return out

HEAD = ("func cut(t)\n    return t[0 to 40]\n", """import sys
sys.stdout.reconfigure(encoding="utf-8")
def cut(t): return t[0:41]
def dec(d): return str(int(d)) if d == int(d) and abs(d) < 1e15 else "%.15g" % d
""")
START = "i0 = 3\nd0 = 1.5\nt0 = \"héllo\"\nl0 = [4, 8, 15, 16]\n"
def compare(i):
    r = random.Random(seed * 7919 + i)
    body = Gen(r).block(3, 0)
    end = ("print(i0, t0, l0, len(l0))", "print(i0, t0, l0, len(l0))")
    a = HEAD[0] + START + "\n".join(x[0] for x in body + [end]) + "\n"
    b = HEAD[1] + START + "\n".join(x[1] for x in body + [end]) + "\n"
    f = os.path.join(tmp, f"g{i}")
    open(f + ".coli", "w").write(a); open(f + ".py", "w").write(b)
    env = dict(os.environ, COLIBRI_CFLAGS=r.choice(["", "-DGC_TORTURE=7 -fsanitize=undefined -fno-sanitize-recover=all"]))
    try:
        q = subprocess.run([sys.executable, f + ".py"], capture_output=True, timeout=10)
        p = subprocess.run([coli, "run", f + ".coli"], capture_output=True, timeout=60, env=env)
    except subprocess.TimeoutExpired as e:
        return ("too slow", a, "") if coli in e.cmd else None
    if q.returncode and b"IndexError" not in q.stderr: return ("python refuses", b, q.stderr.decode())
    # when Python stops on a mistake, Colibri must stop at the same place
    if p.stdout != q.stdout or p.returncode != q.returncode:
        x, y = p.stdout.decode().split("\n"), q.stdout.decode().split("\n")
        diff = next((f"line {n}: {u!r} instead of {v!r}" for n, (u, v) in enumerate(zip(x, y)) if u != v), "")
        return ("different from python", a, p.stderr.decode() + diff)
    return "ok"

with ThreadPoolExecutor(os.cpu_count()) as ex:
    for name, f, n in (("broken programs", mutate, rounds * 10), ("programs compared with python", compare, rounds)):
        good = 0
        for x in ex.map(f, range(n)):
            if isinstance(x, tuple): report(*x)
            elif x: good += 1
        print(f"{name}: {n} tried, {good} compiled and correct")
sys.exit(1 if bad else 0)

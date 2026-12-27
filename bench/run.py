#!/usr/bin/env python3
"""Times the same programs in Colibri, Rust and Python.
"Rust+ovf" is Rust with overflow checks on, which Colibri always has. Usage: bench/run.py [--no-python] [names]"""
import os, subprocess, sys, tempfile, time
here = os.path.dirname(os.path.abspath(__file__))
coli = os.path.join(here, "..", "target", "release", "coli")
args = [a for a in sys.argv[1:] if not a.startswith("-")]
names = args or sorted(f[:-5] for f in os.listdir(here) if f.endswith(".coli"))
tmp = tempfile.mkdtemp()
os.environ.setdefault("COLIBRI_CACHE", os.path.join(here, "..", "target", "tmp", "cache"))
mac = sys.platform == "darwin"
arm = os.uname().machine in ("arm64", "aarch64")
system = ["--mac" if mac else "--linux"]
end = ("-mac" + ("" if arm else "-intel")) if mac else ("-linux" + ("-arm" if arm else ""))

def best(cmd, times):
    t, out = 1e9, ""
    for _ in range(times):
        s = time.perf_counter()
        out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
        t = min(t, time.perf_counter() - s)
    return t, out.strip()

print(f"{'':10}{'Colibri':>10}{'Rust':>10}{'Rust+ovf':>10}{'Python':>10}   Colibri/Rust")
for n in names:
    src = os.path.join(here, n)
    subprocess.run(["rustc", "-C", "opt-level=3", "-A", "warnings", src + ".rs", "-o", f"{tmp}/{n}-rs"], check=True)
    subprocess.run([coli, "build", src + ".coli", "-o", f"{tmp}/{n}"] + system, check=True, capture_output=True)
    c, co = best([f"{tmp}/{n}{end}"], 5)
    r, ro = best([f"{tmp}/{n}-rs"], 5)
    subprocess.run(["rustc", "-C", "opt-level=3", "-C", "overflow-checks=on", "-A", "warnings", src + ".rs", "-o", f"{tmp}/{n}-rs"], check=True)
    k, ko = best([f"{tmp}/{n}-rs"], 5)
    line = f"{n:10}{c:9.3f}s{r:9.3f}s{k:9.3f}s"
    outs = {co, ro, ko}
    if "--no-python" not in sys.argv:
        p, po = best([sys.executable, src + ".py"], 1)
        outs.add(po)
        line += f"{p:9.1f}s"
    else:
        line += " " * 10
    print(line + f"   {c / r:.2f}x" + ("" if len(outs) == 1 else f"   DIFFERENT RESULTS {outs}"), flush=True)

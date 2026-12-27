#!/usr/bin/env python3
"""Opens a real window. On Linux it also types, clicks and looks at the screen (needs xvfb, xdotool and imagemagick):
xvfb-run -s "-screen 0 800x600x24" python3 tests/window.py"""
import os, platform, re, subprocess, sys, tempfile, time
here = os.path.dirname(os.path.abspath(__file__))
coli = os.path.join(here, "..", "target", "release", "coli")
exe = os.path.join(tempfile.mkdtemp(), "window")
system = {"Windows": "--windows", "Linux": "--linux", "Darwin": "--mac"}[platform.system()]
arm = platform.machine().lower() in ("arm64", "aarch64")
subprocess.run([coli, "build", os.path.join(here, "window.coli"), "-o", exe, system], check=True)
exe += {"Windows": "-windows.exe", "Linux": "-linux-arm" if arm else "-linux", "Darwin": "-mac" if arm else "-mac-intel"}[platform.system()]
out = open(exe + ".txt", "w+b")
start = time.time()
p = subprocess.Popen([exe], stdout=out, stderr=subprocess.STDOUT)
want = "open\nend False\n"
if platform.system() == "Linux":
    def x(*a): return subprocess.run(a, check=True, capture_output=True, text=True, timeout=25).stdout.strip()
    for _ in range(40):
        time.sleep(.25)
        w = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "Colibri test"], capture_output=True, text=True).stdout.split()
        if w or p.poll() is not None: break
    assert w, "no window: " + open(exe + ".txt").read()
    w = w[0]
    time.sleep(.5)
    x("xdotool", "windowfocus", w); time.sleep(.3)
    x("xdotool", "keydown", "a"); time.sleep(1.2); x("xdotool", "keyup", "a")  # it repeats, but went down once
    for k in ("7", "Left", "space", "Shift_L"): x("xdotool", "key", k); time.sleep(.1)
    x("xdotool", "mousemove", "--window", w, "150", "110", "click", "1"); time.sleep(.3)
    look = x("import", "-window", w, "-format", "%w %h %[pixel:p{5,5}] %[pixel:p{110,110}] %[pixel:p{218,138}] %[pixel:p{222,142}]", "info:")
    print(look)
    colors = [tuple(round(float(v)) for v in re.findall(r"[\d.]+", c)[:3]) for c in re.findall(r"rgba?\(([^)]*)\)", look)]
    assert look.startswith("320 240 ") and colors == [(18, 52, 86), (255, 77, 77), (255, 77, 77), (18, 52, 86)], colors
    x("xdotool", "key", "Escape")
    want = "open\ndown a\ndown 7\ndown left\ndown space\ndown shift\nclick 150 110\ndown escape\nend true\n"
code = p.wait(timeout=60)
took = time.time() - start
got = open(exe + ".txt", encoding="utf-8").read().replace("False", "false")
want = want.replace("False", "false")
print(got, "exit", code, "after", round(took, 1), "seconds")
assert code == 0 and got == want, want
assert platform.system() == "Linux" or 9 < took < 25  # 600 images, 60 per second

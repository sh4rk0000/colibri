#!/usr/bin/env python3
"""Opens a real window, and plays the user: keys, letters with accents, mouse and wheel.
On Linux it also looks at the screen (needs xvfb, xdotool and imagemagick):
xvfb-run -s "-screen 0 800x600x24" python3 tests/window.py"""
import ctypes, os, platform, re, subprocess, sys, tempfile, time
sys.stdout.reconfigure(encoding="utf-8")  # Windows would show the accents as question marks
here = os.path.dirname(os.path.abspath(__file__))
coli = os.path.join(here, "..", "target", "release", "coli")
exe = os.path.join(tempfile.mkdtemp(), "window")
os.environ["COLIBRI_LANG"] = "en"
os.environ.setdefault("COLIBRI_CACHE", os.path.abspath(os.path.join(here, "..", "target", "tmp", "cache")))
system = {"Windows": "--windows", "Linux": "--linux", "Darwin": "--mac"}[platform.system()]
arm = platform.machine().lower() in ("arm64", "aarch64")
subprocess.run([coli, "build", os.path.join(here, "window.coli"), "-o", exe, system], check=True)
exe += {"Windows": "-windows.exe", "Linux": "-linux-arm" if arm else "-linux", "Darwin": "-mac" if arm else "-mac-intel"}[platform.system()]
out = open(exe + ".txt", "w+b")
start = time.time()
p = subprocess.Popen([exe], stdout=out, stderr=subprocess.STDOUT)
keys = ["open", "down a", "down 7", "down left", "down space", "down shift", r"typed a+7 "]
mouse = ["click left 150 110", "click right 10 12", "typed Zoé", "wheel 2", "pads false"]
want = keys + mouse + ["end false"]


def linux():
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
    for k in ("7", "Left", "space", "Shift_L", "Return"): x("xdotool", "key", k); time.sleep(.1)
    x("xdotool", "mousemove", "--window", w, "150", "110", "click", "1"); time.sleep(.1)
    x("xdotool", "mousemove", "--window", w, "10", "12", "click", "3"); time.sleep(.1)
    x("xdotool", "type", "--delay", "200", "Zoé"); x("xdotool", "key", "Return"); time.sleep(.1)
    x("xdotool", "click", "5"); time.sleep(.1); x("xdotool", "click", "5"); time.sleep(.2)
    look = x("import", "-window", w, "-format", "%w %h %[pixel:p{5,5}] %[pixel:p{110,110}] %[pixel:p{218,138}] %[pixel:p{222,142}]", "info:")
    print(look)
    colors = [tuple(round(float(v)) for v in re.findall(r"[\d.]+", c)[:3]) for c in re.findall(r"rgba?\(([^)]*)\)", look)]
    assert look.startswith("320 240 ") and colors == [(18, 52, 86), (255, 77, 77), (255, 77, 77), (18, 52, 86)], colors
    x("xdotool", "key", "Escape")
    want[-1:] = ["down escape", "end true"]
    want.insert(want.index("typed Zoé"), "down shift")  # for the Z


def windows():
    user = ctypes.windll.user32
    user.FindWindowW.restype = ctypes.c_void_p
    user.PostMessageW.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_size_t, ctypes.c_ssize_t]
    for _ in range(40):
        time.sleep(.25)
        w = user.FindWindowW("Colibri", None)
        if w: break
    assert w, "no window"
    size = (ctypes.c_long * 4)()
    user.GetClientRect(ctypes.c_void_p(w), size)
    at = lambda x, y: int((x + .5) * size[2] / 320) | int((y + .5) * size[3] / 240) << 16
    def send(kind, a, b=0): user.PostMessageW(w, kind, a, b); time.sleep(.06)
    char, wheel = 0x102, 0x20A
    def key(k, times=1):  # like a real keyboard: the place of the key, and two bits that say that it goes up, else that also makes a letter
        place = user.MapVirtualKeyW(k, 0) << 16 | 1
        for _ in range(times): send(0x100, k, place)
        send(0x101, k, place | 0xC0000000)
    time.sleep(.5)
    key(0x41, 3)
    for k in (0x37, 0x25, 0x20, 0x10, 0x0D): key(k)
    want[len(keys) - 1] = "typed aaa7 "  # a went down 3 times
    send(0x201, 1, at(150, 110)); send(0x202, 0, at(150, 110))
    send(0x204, 2, at(10, 12)); send(0x205, 0, at(10, 12))
    for c in "Zoé": send(char, ord(c))
    key(0x0D)
    for _ in range(2): send(wheel, (-120 & 0xFFFF) << 16)


def mac():  # only when this program may send keys to the others, and with a keyboard from the USA
    cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
    cg.CGPreflightPostEventAccess.restype = ctypes.c_bool
    if not cg.CGPreflightPostEventAccess():
        print("no permission to send keys: only the window is tested")
        return False
    cg.CGEventCreateKeyboardEvent.restype = ctypes.c_void_p
    cg.CGEventCreateKeyboardEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint16, ctypes.c_bool]
    cg.CGEventSetFlags.argtypes = [ctypes.c_void_p, ctypes.c_uint64]
    cg.CGEventPostToPid.argtypes = [ctypes.c_int32, ctypes.c_void_p]
    def key(code, flags=0):
        for down in (True, False):
            e = cg.CGEventCreateKeyboardEvent(None, code, down)
            cg.CGEventSetFlags(e, flags)
            cg.CGEventPostToPid(p.pid, e)
            time.sleep(.06)
    time.sleep(2)
    for k in (0, 26, 123, 49, 36): key(k)
    key(6, 1 << 17); key(31); key(14, 1 << 19); key(14); key(36)  # Z, o, then the accent and its letter
    return True


sent = {"Linux": linux, "Windows": windows, "Darwin": mac}[platform.system()]()
code = p.wait(timeout=60)
took = time.time() - start
got = open(exe + ".txt", encoding="utf-8").read()
print(got, "exit", code, "after", round(took, 1), "seconds")
if platform.system() == "Darwin":
    typed = sent and "down a" in got  # else another window has the keyboard
    want = ["open"] + (["down a", "down 7", "down left", "down space", "typed a7 ", "typed Zoé"] if typed else []) + ["end false"]
lines = got.splitlines()
assert code == 0 and len(lines) == len(want) and all(re.fullmatch(w, l) for w, l in zip(want, lines)), want
assert platform.system() == "Linux" or 14 < took < 35  # 900 images, 60 per second

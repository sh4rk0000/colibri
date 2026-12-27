#!/usr/bin/env python3
"""Checks that programs built on one system work on the others.
tests/cross.py build   makes every program of tests/ok for every system, in dist/
tests/cross.py run     runs the ones made for this computer and compares their results"""
import glob, os, platform, subprocess, sys, tempfile
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
dist = os.path.join(root, "dist")
os.environ["COLIBRI_LANG"] = "en"
os.environ.setdefault("COLIBRI_CACHE", os.path.abspath(os.path.join(root, "target", "tmp", "cache")))
programs = sorted(glob.glob(os.path.join(root, "tests", "ok", "*.coli")))

if sys.argv[1:] == ["build"]:
    coli = os.path.join(root, "target", "release", "coli")
    os.makedirs(dist, exist_ok=True)
    for p in programs:
        subprocess.run([coli, "build", p, "-o", os.path.join(dist, os.path.basename(p)[:-5])], check=True)
elif sys.argv[1:] == ["run"]:
    arm = platform.machine().lower() in ("arm64", "aarch64")
    end = {"Windows": "-windows.exe", "Linux": "-linux-arm" if arm else "-linux", "Darwin": "-mac" if arm else "-mac-intel"}[platform.system()]
    bad = 0
    for p in programs:
        exe = os.path.join(dist, os.path.basename(p)[:-5] + end)
        if platform.system() != "Windows":
            os.chmod(exe, 0o755)
        keys = p[:-5] + ".keys"  # what the user does, see game_play in included/game.c
        r = subprocess.run([exe, tempfile.gettempdir(), "é b"], input=b"20\n" * 50, capture_output=True, cwd=root, env={**os.environ, "COLIBRI_NO_WINDOW": keys if os.path.exists(keys) else "3"})
        ok = r.returncode == 0 and r.stdout == open(p[:-5] + ".out", "rb").read()
        print("ok  " if ok else "BAD ", os.path.basename(exe))
        if not ok:
            bad += 1
            sys.stdout.buffer.write(r.stdout[-2000:] + r.stderr + f"\nexit {r.returncode}\n".encode())
    sys.exit(1 if bad else 0)
else:
    sys.exit(__doc__)

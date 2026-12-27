#!/usr/bin/env python3
"""Checks install.sh (Mac, Linux) and install.ps1 (Windows) with small false releases, served by this
computer. Everything goes in a temporary folder. On Windows the Path of the user changes too, and is
put back at the end: there it only runs on the computers of GitHub (CI=1)."""
import glob, hashlib, http.server, io, os, platform, shutil, signal, stat, subprocess, sys, tarfile, tempfile, threading, time, zipfile
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
windows = platform.system() == "Windows"
arm = platform.machine().lower() in ("arm64", "aarch64")
exe = "coli.exe" if windows else "coli"
real = open(os.path.join(root, "target", "release", exe), "rb").read()
name = "windows" if windows else "mac" if platform.system() == "Darwin" and arm else "mac-intel" if platform.system() == "Darwin" else "linux-arm" if arm else "linux"
pack = f"colibri-{name}.zip" if windows else f"colibri-{name}.tar.xz"
top = tempfile.mkdtemp(prefix="colibri-install-")

# ---- the false GitHub
served, slow = {}, threading.Event()
class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = served.get(self.path[1:])
        self.send_response(200 if body is not None else 404)
        self.send_header("Content-Length", str(len(body or b"")))
        self.send_header("Content-Type", "text/plain" if self.path.endswith(".ps1") else "application/octet-stream")
        self.end_headers()
        if slow.is_set() and self.path.endswith(pack):
            self.wfile.write(body[:len(body) // 2]); self.wfile.flush(); time.sleep(20)
        elif body: self.wfile.write(body)
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
server.daemon_threads = True
threading.Thread(target=server.serve_forever, daemon=True).start()
address = f"http://127.0.0.1:{server.server_port}"

def release(mark, program=real, sums=None, archive=None):
    files = {exe: program, "examples/guess.coli": b"print(1)\n", "zig/zig": b"", "mark.txt": mark.encode()}
    b = io.BytesIO()
    if windows:
        with zipfile.ZipFile(b, "w") as z:
            for n, data in files.items(): z.writestr("colibri/" + n, data)
    else:
        with tarfile.open(fileobj=b, mode="w:xz") as t:
            for n, data in files.items():
                i = tarfile.TarInfo("colibri/" + n); i.size = len(data); i.mode = 0o755
                t.addfile(i, io.BytesIO(data))
    body = archive or b.getvalue()
    served.clear()
    served[pack] = body
    served["SHA256SUMS"] = (f"{'0' * 64}  other.zip\n{hashlib.sha256(body).hexdigest()}  {pack}\n" if sums is None else sums).encode()
    served["install.ps1"] = open(os.path.join(root, "install.ps1"), "rb").read()

def check(ok, what, text=""):
    if not ok:
        print(f"BAD  {what}\n{text}")
        sys.exit(1)
def good(r, what, *words):
    check(r.returncode == 0 and "Error" not in r.stdout and all(w in r.stdout for w in words), what, r.stdout)
    print("ok  ", what)

def tree(d):
    """What is in a folder: {name: text or link}"""
    out = {}
    for base, dirs, files in os.walk(d):
        for f in dirs + files:
            p = os.path.join(base, f)
            out[os.path.relpath(p, d)] = os.readlink(p) if os.path.islink(p) else open(p, "rb").read() if os.path.isfile(p) else None
    return out

# ---- Mac and Linux
def unix():
    tools = "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
    def env(home, shell="/bin/sh", **more): return {"HOME": home, "PATH": tools, "SHELL": shell, "COLIBRI_DOWNLOAD": address, "COLIBRI_LANG": "en", **more}
    def call(args, e, **k): return subprocess.run(args, env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, **k)
    def script(e, *args, sh="sh"): return call([sh, "-s", *args], e, stdin=open(os.path.join(root, "install.sh")))
    def new_home(n):
        h = os.path.join(top, n); os.makedirs(h); return h
    def coli(home): return os.path.join(home, ".colibri", "bin", "coli")
    def mark(home): return open(os.path.join(os.path.dirname(os.path.realpath(coli(home))), "mark.txt")).read()
    def here(home, want, what, text=""):
        """This version works, and nothing else is left."""
        r = call([coli(home), "version"], env(home))
        check(r.returncode == 0 and mark(home) == want, what + ": the version", text + r.stdout)
        left = os.listdir(os.path.join(home, ".colibri"))
        check(len(left) == 3 and len(glob.glob(home + "/.colibri/app-*")) == 1, what + ": what is left", f"{left}")
        check(os.path.isfile(home + "/.colibri/examples/guess.coli"), what + ": the examples")

    # every shell can run the installer, and finds `coli` after
    mac = platform.system() == "Darwin"
    opens = {"zsh": ("-ic", ".zshrc"), "bash": ("-lc", ".bash_profile") if mac else ("-ic", ".bashrc"), "sh": ("-lc", ".profile"), "dash": ("-lc", ".profile"),
             "fish": ("-c", ".config/fish/conf.d/colibri.fish")}
    for shell, (option, rc) in opens.items():
        path = shutil.which(shell, path=tools)
        if not path: print("--  ", shell, "is not on this computer"); continue
        home = new_home(f"home of {shell}")
        before = {}
        if shell != "fish":
            before = {rc: b"# mine"}  # without an end of line
            open(os.path.join(home, rc), "wb").write(b"# mine")
        release("one")
        r = script(env(home, path), sh=path if shell != "fish" else "sh")
        good(r, f"{shell}: install", "is ready, in ~/.colibri", rc, "coli new hello", "Open a new terminal")
        here(home, "one", shell, r.stdout)
        r = script(env(home, path), sh=path if shell != "fish" else "sh")
        good(r, f"{shell}: again", "already the newest")
        text = open(os.path.join(home, rc)).read()
        check(text.count(".colibri/bin") == (2 if shell == "fish" else 1), "one line", text)
        r = call([path, option, "command -v coli; coli version"], env(home, path))
        check(f"{home}/.colibri/bin/coli\ncolibri " in r.stdout, f"{shell}: a new terminal", r.stdout)
        release("two")
        good(call([coli(home), "update"], env(home, path)), f"{shell}: coli update", "is ready")
        here(home, "two", shell)
        cache = os.path.join(home, "Library/Caches" if mac else ".cache", "colibri")
        os.makedirs(cache)
        good(call([coli(home), "uninstall"], env(home, path)), f"{shell}: coli uninstall", "removed")
        after = {k: v for k, v in tree(home).items() if v is not None and "history" not in k and "fish_variables" not in k}
        check({k: v.strip() for k, v in after.items()} == before and not os.path.exists(cache), "nothing is left", f"{after}")

    # problems: the version that is there still works
    home = new_home("careful")
    release("one")
    good(script(env(home)), "install")
    def bad(what, *words, e=None, args=()):
        r = script(e or env(home), *args)
        check(r.returncode == 1 and r.stdout.count("Error: ") == 1 and all(w in r.stdout for w in words), what, f"exit {r.returncode}\n{r.stdout}")
        here(home, "one", what, r.stdout)
        print("ok  ", what)
    release("three", sums=f"{'1' * 64}  {pack}\n"); bad("a wrong sum", "damaged", "nothing was changed")
    release("three", sums=""); bad("no download for this computer", "no download for this computer")
    release("three"); del served["SHA256SUMS"]; bad("no sums", "no file SHA256SUMS")
    release("three"); del served[pack]; bad("no file", "no file " + pack)
    release("three", archive=b"hello"); bad("a broken archive", "can't unpack")
    release("three", program=b"#!/bin/sh\necho 'GLIBC_9 not found' >&2\nexit 1\n"); bad("a program that doesn't start", "doesn't start", "GLIBC_9")
    release("three")
    bad("no network", "Is this computer online?", e=env(home, COLIBRI_DOWNLOAD="http://127.0.0.1:1"))
    bad("no home", "HOME is not set", e=env("/nowhere/at/all"))
    bad("a wrong word", "I don't know `hello`", args=["hello"])

    # with false programs in front
    def false(n, **programs):
        d = os.path.join(top, "false " + n); os.makedirs(d)
        for p, text in programs.items():
            f = os.path.join(d, p); open(f, "w").write("#!/bin/sh\n" + text + "\n"); os.chmod(f, 0o755)
        return env(home, PATH=d + ":" + tools)
    uname = 'if [ "$1" = -s ]; then echo {}; else echo {}; fi'
    bad("a full disk", "Is the disk full?", e=false("disk", curl="exit 23"))
    bad("a full disk while unpacking", "Is the disk full?", "No space left", e=false("tar", tar="echo 'No space left on device' >&2; exit 1"))
    bad("an old processor", "this processor (i686)", e=false("i686", uname=uname.format("Linux", "i686")))
    bad("another system", "no Colibri for FreeBSD", e=false("bsd", uname=uname.format("FreeBSD", "amd64")))
    bad("Git Bash on Windows", "open PowerShell", "install.ps1 | iex", e=false("mingw", uname=uname.format("MINGW64_NT-10.0", "x86_64")))
    bad("a 32-bit Linux", "32-bit", e=false("bits", uname=uname.format("Linux", "aarch64"), getconf="echo 32"))
    bad("sudo", "no need for sudo", e={**false("sudo", id="echo 0"), "SUDO_USER": "zoe"})
    for missing in ("curl", "tar", "xz"):
        d = os.path.join(top, "without " + missing); os.makedirs(d)
        for t in "sh uname sysctl getconf curl tar xz mkdir rm sed head cut printf readlink id cat grep".split():
            p = shutil.which(t, path=tools)
            if p and t != missing: os.symlink(p, os.path.join(d, t))
        f = os.path.join(d, "uname"); os.remove(f)  # xz is only needed on Linux
        open(f, "w").write("#!/bin/sh\n" + uname.format("Linux", "x86_64") + "\n"); os.chmod(f, 0o755)
        bad(f"without {missing}", f"`{missing}`", "sudo apt install", e=env(home, PATH=d))

    # stopped in the middle of the download
    for sig in (signal.SIGTERM, signal.SIGKILL):
        slow.set()
        p = subprocess.Popen(["sh", os.path.join(root, "install.sh")], env=env(home), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        for _ in range(200):
            if any(os.path.getsize(f) for f in glob.glob(home + "/.colibri/new-*/" + pack)): break
            time.sleep(.05)
        else: check(False, "the download starts")
        os.killpg(p.pid, sig); p.wait(); slow.clear()
        check(call([coli(home), "version"], env(home)).returncode == 0 and mark(home) == "one", "stopped")
        print("ok  ", "stopped by", sig.name)
        if sig == signal.SIGTERM: here(home, "one", "nothing is left")
    good(script(env(home)), "after that, it works")
    here(home, "three", "after that")

    # the file of the shell is a link, or can't be written
    home = new_home("links")
    open(home + "/real", "w").write("# mine\n"); os.symlink("real", home + "/.zshrc")
    good(script(env(home, "/bin/zsh")), "a link")
    check(os.path.islink(home + "/.zshrc") and ".colibri" in open(home + "/real").read(), "the link stays")
    good(call([coli(home), "uninstall"], env(home)), "uninstall with a link")
    check(os.path.islink(home + "/.zshrc") and open(home + "/real").read() == "# mine\n", "the link stays")
    if os.getuid():
        os.chmod(home + "/real", stat.S_IRUSR)
        good(script(env(home, "/bin/zsh")), "a file that can't be written", "Add this line to it yourself:\n  export PATH=")

    other = os.path.join(top, "coli"); open(other, "wb").write(real); os.chmod(other, 0o755)
    for what in ("update", "uninstall"):
        r = call([other, what], env(home))
        check(r.returncode == 1 and "was not put there by the installer" in r.stdout, what + " of another coli", r.stdout)

# ---- Windows
def win(shell):
    import winreg
    home = os.path.join(top, "home of " + shell); os.makedirs(home)
    base = os.path.join(home, ".colibri"); app = os.path.join(base, "app")
    def env(**more): return {**os.environ, "USERPROFILE": home, "LOCALAPPDATA": os.path.join(home, "Local"), "COLIBRI_DOWNLOAD": address, "COLIBRI_LANG": "en", **more}
    def call(line, **more): return subprocess.run([shell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", line], env=env(**more), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
    def script(**more): return call(f"irm {address}/install.ps1 | iex", **more)
    def user_path():
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as k:
            try: return winreg.QueryValueEx(k, "Path")
            except FileNotFoundError: return ("", winreg.REG_EXPAND_SZ)
    def here(want, what, text=""):
        r = subprocess.run([os.path.join(app, exe), "version"], stdout=subprocess.PIPE, text=True)
        check(r.returncode == 0 and open(os.path.join(app, "mark.txt")).read() == want, what + ": the version", text)
        check(os.listdir(base) == ["app"], what + ": what is left", f"{os.listdir(base)}")
    before = user_path()
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment", 0, winreg.KEY_SET_VALUE) as k:
            winreg.SetValueEx(k, "Path", 0, winreg.REG_EXPAND_SZ, r"%USERPROFILE%\mine;C:\other")
        release("one")
        r = script(); good(r, f"{shell}: install", "is ready", "new terminals", "coli new hello"); here("one", "install", r.stdout)
        check(user_path() == (rf"%USERPROFILE%\mine;C:\other;{app}", winreg.REG_EXPAND_SZ), "the Path", f"{user_path()}")
        r = call(f"irm {address}/install.ps1 | iex; coli version"); good(r, f"{shell}: again", "already the newest", "\ncolibri ")
        check(user_path()[0].count(app) == 1, "once in the Path")
        r = subprocess.run([os.path.join(app, exe), "update"], env=env(), capture_output=True, text=True)
        check(r.returncode == 1 and "install.ps1 | iex" in r.stderr, "coli update shows the line", r.stderr)
        release("two"); r = script(); good(r, f"{shell}: update", "is ready"); here("two", "update", r.stdout)

        def bad(what, *words, **more):
            r = script(**more)
            check(r.stdout.count("Error: ") == 1 and all(w in r.stdout for w in words), what, r.stdout)
            here("two", what, r.stdout); print("ok  ", what)
        release("three", sums=f"{'1' * 64}  {pack}\n"); bad("a wrong sum", "damaged")
        release("three", sums=""); bad("no download for Windows", "no download for Windows")
        release("three"); del served["SHA256SUMS"]; bad("no sums", "no file SHA256SUMS")
        release("three"); del served[pack]; bad("no file", "no file " + pack)
        release("three", archive=b"hello"); bad("a broken archive", "can't unpack")
        release("three", program=b"hello"); bad("a program that doesn't start", "doesn't start")
        release("three")
        bad("no network", "online", COLIBRI_DOWNLOAD="http://127.0.0.1:1")
        with open(os.path.join(app, "mark.txt")): bad("in use", "being used")
        # cut between the two moves
        os.rename(app, os.path.join(base, "app-old")); os.makedirs(os.path.join(base, "app-new", "x"))
        served["SHA256SUMS"] = b""; script()
        here("two", "the old version comes back")
        release("three"); good(script(), "after that, it works", "is ready"); here("three", "after that")
        good(call(f"& ([scriptblock]::Create((irm {address}/install.ps1))) uninstall"), f"{shell}: uninstall", "removed")
        check(not os.path.exists(base) and user_path()[0] == r"%USERPROFILE%\mine;C:\other", "nothing is left", f"{user_path()}")
    finally:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment", 0, winreg.KEY_SET_VALUE) as k:
            winreg.SetValueEx(k, "Path", 0, before[1], before[0])

try:
    if windows:
        if not os.environ.get("CI"): sys.exit("On Windows this test changes the Path of the user for a moment: set CI=1 to accept.")
        for shell in ("powershell", "pwsh"):
            if shutil.which(shell): win(shell)
    else: unix()
    print("the installer works")
finally:
    shutil.rmtree(top, ignore_errors=True)

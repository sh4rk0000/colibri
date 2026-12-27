"""Plays an editor that debugs a program with `coli step --debugger`, and plays the keyboard of `coli step`.
For tests/fuzz.py: a program must show the same thing when somebody looks at it."""
import json, os, subprocess, threading

def start(coli, args, folder, **more):
    return subprocess.Popen([coli, "step"] + args, cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, **more)

def editor(coli, file, choose, args=(), most=400, answers=lambda n: "20", seconds=120):
    """What the program shows, and its mistake or None. `choose()` gives the next move, like "stepIn",
    and after `most` moves it only goes on. A None alone: this program can't be shown step by step."""
    p = start(coli, ["--debugger"], os.path.dirname(file))
    seq, shown, asked, moves = 0, [], 0, 0
    late = threading.Timer(seconds, p.kill)
    late.start()
    def send(command, **arguments):
        nonlocal seq
        seq += 1
        m = json.dumps({"seq": seq, "type": "request", "command": command, "arguments": arguments}).encode()
        p.stdin.write(b"Content-Length: %d\r\n\r\n" % len(m) + m)
        p.stdin.flush()
    def read():
        size = p.stdout.readline()
        if not size: raise AssertionError("it stopped: " + p.stderr.read().decode())
        p.stdout.readline()
        return json.loads(p.stdout.read(int(size.split()[1])))
    problem = None
    send("launch", program=file, args=list(args))
    try:
        while True:
            m = read()
            kind, body = m.get("event") or m["command"], m.get("body") or {}
            if kind == "launch" and not m["success"]: return None
            if kind == "initialized": send("configurationDone")
            if kind == "output" and "mistake of `coli step`" in body["output"]: raise AssertionError(body["output"])
            if kind == "output" and body["category"] == "stdout": shown.append(body["output"])
            if kind == "output" and body["category"] == "console" and "asks" in body["output"]:
                answer = answers(asked)
                asked += 1
                send("evaluate", expression=answer, context="repl")
                while not (kind := read()).get("event") == "output": pass  # the answer, that the terminal would show
                assert kind["body"]["output"] == answer + "\n", kind
            if kind == "stopped":
                if body["reason"] == "exception": problem = body["text"]
                # everything can be looked at, everywhere
                send("stackTrace", threadId=1)
                while (m := read())["type"] != "response": pass
                for f in m["body"]["stackFrames"][:3]:
                    send("scopes", frameId=f["id"])
                    for s in read()["body"]["scopes"]:
                        send("variables", variablesReference=s["variablesReference"])
                        for v in read()["body"]["variables"][:5]:
                            if v["variablesReference"]:
                                send("variables", variablesReference=v["variablesReference"])
                                read()
                moves += 1
                move = choose() if moves < most else "continue"
                if move in ("stepBack", "reverseContinue"): problem = None
                send(move, threadId=1)
            if kind == "terminated": return "".join(shown), problem
    finally:
        late.cancel()
        p.kill()
        p.communicate()

def keyboard(coli, file, keys, args=(), **more):
    """The exit code and the screens."""
    p = start(coli, [os.path.basename(file)] + list(args), os.path.dirname(file), **more)
    out, err = p.communicate(keys.encode(), timeout=60)
    return p.returncode, out.decode(), err.decode()

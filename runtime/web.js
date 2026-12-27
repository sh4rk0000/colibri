// The small computer that a program finds in a web page: its files, its clock, its end.
// What can be seen is in page.js. The tests use this file alone, without a browser.
//
// machine(code, files, host) gives a promise. `files`: a Map from "folder/name.txt" to a Uint8Array
// ("folder/" alone makes an empty one).
//   host.out(which, bytes)     the program writes something; which: 1, or 2 for an error
//   host.now()                 seconds since 1970
//   host.page                  the functions `page_...` of the C code
//   host.save(name, bytes)     a file changed; without bytes: it is gone
//   host.env                   the settings that a program finds with getenv
//   host.say(text)             the same text in the language of the user
"use strict";

async function machine(code, files, host) {
    const NOT_THERE = 44, EXISTS = 20, NOT_A_FOLDER = 54, IS_FOLDER = 31, BAD_FILE = 8, WRONG = 28, NOT_EMPTY = 55;
    const END = {};
    const things = new Map(); // name -> {id, folder} or {id, data, size}
    const changed = new Set();
    let last = 0, all;
    const make = (name, thing) => (things.set(name, Object.assign(thing, { id: ++last })), thing);
    const parent = name => name.slice(0, Math.max(name.lastIndexOf("/"), 0));
    const folder = name => {
        if (things.has(name)) return;
        folder(parent(name));
        make(name, { folder: true });
    };
    make("", { folder: true });
    for (const [name, data] of files) {
        folder(parent(name));
        if (!name.endsWith("/")) make(name, { data, size: data.length });
    }

    const view = () => new DataView(all.memory.buffer);
    const bytes = (at, n) => new Uint8Array(all.memory.buffer, at, n);
    const text = (at, n) => new TextDecoder().decode(bytes(at, n));
    const path = (at, n) => {
        const parts = [];
        for (const p of text(at, n).split("/")) {
            if (p === "..") parts.pop();
            else if (p && p !== ".") parts.push(p);
        }
        return parts.join("/");
    };
    const open = [{ kind: 2 }, { kind: 2 }, { kind: 2 }, { kind: 3, name: "", thing: things.get("") }];
    const pieces = (at, n) => Array.from({ length: n }, (_, i) => bytes(view().getUint32(at + i * 8, true), view().getUint32(at + i * 8 + 4, true)));
    const read = (f, list, n, from, done) => {
        if (!f) return BAD_FILE;
        if (f.kind === 2) return view().setUint32(done, 0, true), 0;
        if (f.thing.folder) return IS_FOLDER;
        let at = from;
        for (const p of pieces(list, n)) {
            const part = f.thing.data.subarray(at, Math.min(at + p.length, f.thing.size));
            p.set(part);
            at += part.length;
        }
        view().setUint32(done, at - from, true);
        return 0;
    };
    const resize = (t, size) => {
        if (size > t.data.length) {
            const bigger = new Uint8Array(size * 2);
            bigger.set(t.data.subarray(0, t.size));
            t.data = bigger;
        } else if (size > t.size) t.data.fill(0, t.size, size);
        t.size = size;
    };
    const write = (f, list, n, from, done) => {
        if (!f || (f.thing && f.thing.folder)) return BAD_FILE;
        let at = from;
        for (const p of pieces(list, n)) {
            if (f.kind === 2) host.out(open.indexOf(f), p);
            else {
                if (at + p.length > f.thing.size) resize(f.thing, at + p.length);
                f.thing.data.set(p, at);
                changed.add(f.name);
            }
            at += p.length;
        }
        view().setUint32(done, at - from, true);
        return 0;
    };
    const describe = (thing, kind, at) => {
        bytes(at, 64).fill(0);
        const v = view();
        v.setBigUint64(at + 8, BigInt(thing ? thing.id : 0), true);
        v.setUint8(at + 16, kind);
        v.setBigUint64(at + 24, 1n, true);
        v.setBigUint64(at + 32, BigInt((thing && thing.size) || 0), true);
        return 0;
    };
    const inside = name => [...things.keys()].filter(k => k && k !== name && parent(k) === name);

    const system = {
        proc_exit() { throw END; },
        random_get(at, n) {
            const b = bytes(at, n);
            for (let i = 0; i < n; i++) b[i] = Math.random() * 256;
            return 0;
        },
        clock_time_get: (_, __, at) => (view().setBigUint64(at, BigInt(Math.round(host.now() * 1e6)) * 1000n, true), 0),
        environ_sizes_get(count, size) {
            const list = Object.entries(host.env || {}).map(([k, v]) => new TextEncoder().encode(k + "=" + v + "\0"));
            view().setUint32(count, list.length, true);
            view().setUint32(size, list.reduce((n, b) => n + b.length, 0), true);
            system.settings = list;
            return 0;
        },
        environ_get(list, at) {
            system.settings.forEach((b, i) => {
                view().setUint32(list + i * 4, at, true);
                bytes(at, b.length).set(b);
                at += b.length;
            });
            return 0;
        },
        fd_prestat_get(fd, at) {
            if (fd !== 3) return BAD_FILE;
            view().setUint32(at, 0, true);
            view().setUint32(at + 4, 1, true);
            return 0;
        },
        fd_prestat_dir_name: (_, at) => (bytes(at, 1)[0] = 47, 0),
        fd_fdstat_get(fd, at) {
            const f = open[fd];
            if (!f) return BAD_FILE;
            bytes(at, 24).fill(255);
            view().setUint8(at, f.kind);
            view().setUint16(at + 2, 0, true);
            return 0;
        },
        fd_fdstat_set_flags: () => 0,
        fd_filestat_get: (fd, at) => open[fd] ? describe(open[fd].thing, open[fd].kind, at) : BAD_FILE,
        fd_filestat_set_size(fd, size) {
            resize(open[fd].thing, Number(size));
            changed.add(open[fd].name);
            return 0;
        },
        fd_read(fd, list, n, done) {
            const e = read(open[fd], list, n, open[fd] && open[fd].at, done);
            if (!e && open[fd].thing) open[fd].at += view().getUint32(done, true);
            return e;
        },
        fd_pread: (fd, list, n, from, done) => read(open[fd], list, n, Number(from), done),
        fd_write(fd, list, n, done) {
            const f = open[fd], from = f && f.thing ? (f.end ? f.thing.size : f.at) : 0;
            const e = write(f, list, n, from, done);
            if (!e && f.thing) f.at = from + view().getUint32(done, true);
            return e;
        },
        fd_pwrite: (fd, list, n, from, done) => write(open[fd], list, n, Number(from), done),
        fd_seek(fd, by, from, at) {
            const f = open[fd];
            if (!f || !f.thing) return BAD_FILE;
            const to = Number(by) + (from === 1 ? f.at : from === 2 ? f.thing.size : 0);
            if (to < 0) return WRONG;
            f.at = to;
            view().setBigUint64(at, BigInt(to), true);
            return 0;
        },
        fd_sync: () => 0,
        fd_close(fd) {
            if (!open[fd]) return BAD_FILE;
            delete open[fd];
            return 0;
        },
        fd_readdir(fd, at, room, from, used) {
            const names = inside(open[fd].name).map(k => [new TextEncoder().encode(k.slice(open[fd].name ? open[fd].name.length + 1 : 0)), things.get(k)]);
            let n = 0;
            for (let i = Number(from); i < names.length && n < room; i++) {
                const [name, thing] = names[i], one = new Uint8Array(24 + name.length), v = new DataView(one.buffer);
                v.setBigUint64(0, BigInt(i + 1), true);
                v.setBigUint64(8, BigInt(thing.id), true);
                v.setUint32(16, name.length, true);
                v.setUint8(20, thing.folder ? 3 : 4);
                one.set(name, 24);
                const part = one.subarray(0, room - n);
                bytes(at + n, part.length).set(part);
                n += part.length;
            }
            view().setUint32(used, n, true);
            return 0;
        },
        path_open(_, __, at, n, how, rights, ___, flags, result) {
            const name = path(at, n);
            let thing = things.get(name);
            if (!n || (n === 1 && text(at, n) === ".")) console.log("OPEN", JSON.stringify(text(at,n)), how);
            if (thing && how & 4) return EXISTS;
            if (thing && how & 2 && !thing.folder) return NOT_A_FOLDER;
            if (thing && thing.folder && rights & 64n) return IS_FOLDER; // to write in it
            if (!thing) {
                if (!(how & 1)) return NOT_THERE;
                const up = things.get(parent(name));
                if (!up) return NOT_THERE;
                if (!up.folder) return NOT_A_FOLDER;
                thing = make(name, { data: new Uint8Array(0), size: 0 });
                changed.add(name);
            } else if (how & 8) {
                if (thing.folder) return IS_FOLDER;
                resize(thing, 0);
                changed.add(name);
            }
            let fd = 4;
            while (open[fd]) fd++;
            open[fd] = { kind: thing.folder ? 3 : 4, name, thing, at: 0, end: flags & 1 };
            view().setUint32(result, fd, true);
            return 0;
        },
        path_filestat_get(_, __, at, n, to) {
            const thing = things.get(path(at, n));
            return thing ? describe(thing, thing.folder ? 3 : 4, to) : NOT_THERE;
        },
        path_create_directory(_, at, n) {
            const name = path(at, n);
            if (things.has(name)) return EXISTS;
            if (!things.has(parent(name))) return NOT_THERE;
            make(name, { folder: true });
            return 0;
        },
        path_unlink_file(_, at, n) {
            const name = path(at, n), thing = things.get(name);
            if (!thing) return NOT_THERE;
            if (thing.folder) return IS_FOLDER;
            things.delete(name);
            changed.add(name);
            return 0;
        },
        path_remove_directory(_, at, n) {
            const name = path(at, n);
            if (inside(name).length) return NOT_EMPTY;
            return things.delete(name) ? 0 : NOT_THERE;
        },
        path_rename(_, at, n, __, to, m) {
            const from = path(at, n), name = path(to, m), thing = things.get(from);
            if (!thing) return NOT_THERE;
            if (thing.folder) return WRONG;
            things.delete(from);
            things.set(name, thing);
            for (const f of open) if (f && f.thing === thing) f.name = name;
            changed.add(from).add(name);
            return 0;
        },
        path_readlink: () => WRONG,
    };
    // what a program can ask for and never needs in a page
    const other = new Proxy(system, { get: (t, k) => t[k] || (() => 52) });
    const module = code instanceof WebAssembly.Module ? code : await WebAssembly.compile(code);
    const wanted = { wasi_snapshot_preview1: {}, page: host.page };
    for (const i of WebAssembly.Module.imports(module)) if (i.module !== "page") wanted[i.module][i.name] = other[i.name];
    all = (await WebAssembly.instantiate(module, wanted)).exports;
    all._initialize();

    const me = {
        call: all,
        bytes,
        text,
        give(b) { // see `given` in runtime/colibri.c
            if (typeof b === "string") b = new TextEncoder().encode(b);
            const at = all.room(b.length);
            if (at) bytes(at, b.length).set(b);
        },
        // Lets the program work until it waits for something. Gives false when it is finished.
        turn() {
            let goes = true;
            try {
                all.turn();
            } catch (e) {
                goes = false;
                if (e !== END) {
                    const deep = e instanceof RangeError || /recursion/.test(e.message);
                    const why = deep ? host.say("a function calls itself too many times without stopping") : host.say("the program broke:") + " " + e.message;
                    host.out(2, new TextEncoder().encode(why + "\n"));
                }
            }
            if (host.save)
                for (const name of changed) {
                    const thing = things.get(name);
                    host.save(name, thing && thing.data.subarray(0, thing.size));
                }
            changed.clear();
            return goes;
        },
    };
    return me;
}

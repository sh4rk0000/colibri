// The graphics card of a page (WebGL 2), for a program with a window: see game_card.c, that has the
// shaders. Nobody sees its canvas: the window takes the image from there, or from the program when
// there is no card.
//   bytes(at, n)       the memory of the program
//   text(at, n)
//   paint(canvas)      shows the image in the window
"use strict";

function makeCard({ bytes, text, paint }) {
    const canvas = document.createElement("canvas");
    let gl, lost = false, shapes, corners, copy, size = [0, 0], target, frame, far = false, letters, white, runs;
    const pictures = new Map();
    let last = 0;
    canvas.addEventListener("webglcontextlost", () => { lost = true; });

    function program(vertex, fragment) {
        const p = gl.createProgram();
        for (const [kind, code] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
            const s = gl.createShader(kind);
            gl.shaderSource(s, code);
            gl.compileShader(s);
            gl.attachShader(p, s);
        }
        gl.linkProgram(p);
        if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error("card");
        gl.useProgram(p);
        gl.uniform1i(gl.getUniformLocation(p, "letters"), 1);
        return { p, size: gl.getUniformLocation(p, "size") };
    }
    function texture(kind, w, h, data, tiles) {
        const t = gl.createTexture();
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, t);
        const [inside, format] = kind === 1 ? [gl.R8, gl.RED] : [gl.RGBA8, gl.RGBA];
        gl.texImage2D(gl.TEXTURE_2D, 0, inside, w, h, 0, format, gl.UNSIGNED_BYTE, data);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, tiles ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
        for (const way of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, way, tiles ? gl.REPEAT : gl.CLAMP_TO_EDGE);
        if (tiles) gl.generateMipmap(gl.TEXTURE_2D);
        return t;
    }
    // Numbers for the shaders: `parts` says how many go together. `each`: once for each shape.
    function numbers(parts, each) {
        const array = gl.createVertexArray(), buffer = gl.createBuffer(), row = parts.reduce((a, b) => a + b) * 4;
        gl.bindVertexArray(array);
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        const from = first => parts.reduce((at, n, i) => (gl.vertexAttribPointer(i, n, gl.FLOAT, false, row, at), at + n * 4), first * row);
        parts.forEach((_, i) => (gl.enableVertexAttribArray(i), gl.vertexAttribDivisor(i, each)));
        from(0);
        return { array, buffer, from };
    }
    function ready(w, h) { // the picture where everything is drawn
        if (lost) return false;
        if (size[0] === w && size[1] === h) return true;
        size = [w, h];
        canvas.width = w;
        canvas.height = h;
        gl.deleteTexture(target);
        target = texture(4, w, h, null);
        gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, target, 0);
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, null);
        far = false;
        return gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
    }
    return {
        card_start(at, n) {
            try {
                gl = canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false, failIfMajorPerformanceCaveat: true });
                if (!gl) return 0;
                const [shape, shapeOut, corner, cornerOut, whole, wholeOut] = text(at, n).split("\0");
                shapes = { ...program(shape, shapeOut), ...numbers([4, 4, 4, 4, 4], 1) };
                corners = { ...program(corner, cornerOut), ...numbers([3, 4, 2], 0) };
                copy = program(whole, wholeOut);
                frame = gl.createFramebuffer();
                white = texture(4, 1, 1, new Uint8Array(4).fill(255));
                gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
                gl.clearDepth(0);
                gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
                return 1;
            } catch (e) {
                return 0;
            }
        },
        card_picture(at, w, h, tiles) {
            if (lost || Math.max(w, h) > gl.getParameter(gl.MAX_TEXTURE_SIZE)) return 0;
            pictures.set(++last, texture(4, w, h, bytes(at, w * h * 4), tiles));
            return last;
        },
        card_forget(id) {
            gl.deleteTexture(pictures.get(id));
            pictures.delete(id);
        },
        card_letter(at, x, y, w, h) { // without a letter: a new empty picture of this size
            if (!at) gl.deleteTexture(letters), letters = texture(1, w, h, null);
            else {
                gl.activeTexture(gl.TEXTURE2);
                gl.bindTexture(gl.TEXTURE_2D, letters);
                gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RED, gl.UNSIGNED_BYTE, bytes(at, w * h));
            }
        },
        card_begin(w, h, start, r, g, b, distances, shapesAt, shapesN, cornersAt, cornersN) {
            if (!ready(w, h)) return 0;
            gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
            gl.viewport(0, 0, w, h);
            gl.enable(gl.BLEND);
            if (distances && !far) {
                const depth = far = gl.createRenderbuffer();
                gl.bindRenderbuffer(gl.RENDERBUFFER, depth);
                gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT32F, w, h);
                gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, depth);
                distances = 1;
            }
            gl.depthMask(true);
            gl.clearColor(b, g, r, 1); // blue is first, like in the program
            gl.clear((start ? gl.COLOR_BUFFER_BIT : 0) | (distances === 1 ? gl.DEPTH_BUFFER_BIT : 0));
            for (const [to, at, n] of [[shapes, shapesAt, shapesN], [corners, cornersAt, cornersN]]) {
                if (!n) continue;
                gl.bindBuffer(gl.ARRAY_BUFFER, to.buffer);
                gl.bufferData(gl.ARRAY_BUFFER, bytes(at, n * 4), gl.STREAM_DRAW);
                gl.useProgram(to.p);
                gl.uniform2f(to.size, w, h);
            }
            gl.activeTexture(gl.TEXTURE1);
            gl.bindTexture(gl.TEXTURE_2D, letters);
            gl.activeTexture(gl.TEXTURE0);
            runs = -2;
            return 1;
        },
        card_run(kind, first, n, id) { // -1: shapes, else triangles: 0 flat, 1 solid, 2 see-through
            const what = kind < 0 ? shapes : corners;
            if (kind !== runs) {
                gl.useProgram(what.p);
                gl.bindVertexArray(what.array);
                (kind > 0 ? gl.enable : gl.disable).call(gl, gl.DEPTH_TEST);
                gl.depthFunc(gl.GREATER);
                gl.depthMask(kind === 1);
            }
            runs = kind;
            gl.bindTexture(gl.TEXTURE_2D, pictures.get(id) || white);
            if (kind >= 0) return gl.drawArrays(gl.TRIANGLES, first, n);
            gl.bindBuffer(gl.ARRAY_BUFFER, what.buffer);
            what.from(first);
            gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, n);
        },
        card_read(at, w, h) {
            if (lost) return 0;
            gl.bindFramebuffer(gl.FRAMEBUFFER, frame);
            gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, bytes(at, w * h * 4));
            return lost || gl.isContextLost() ? 0 : 1;
        },
        card_write(at, w, h) {
            if (!ready(w, h)) return 0;
            gl.activeTexture(gl.TEXTURE2);
            gl.bindTexture(gl.TEXTURE_2D, target);
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, bytes(at, w * h * 4));
            return 1;
        },
        card_show() {
            if (lost || gl.isContextLost()) return 0;
            gl.bindFramebuffer(gl.FRAMEBUFFER, null);
            gl.useProgram(copy.p);
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, target);
            gl.disable(gl.BLEND);
            gl.disable(gl.DEPTH_TEST);
            gl.drawArrays(gl.TRIANGLES, 0, 3);
            paint(canvas);
            return 1;
        },
    };
}

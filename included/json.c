
// ---------------------------------------------------------------- json

// Cuts a JSON text in pieces, the first letter says what each one is:
// k a name in an object, s text, n number, b true or false, 0 null, { and [ open, ] closes
typedef struct {
    Text *t;
    const char *p, *end;
    ListP *out;
    Show s;
    int line, depth;
} Cut;
COLD _Noreturn static void json_fail(Cut *c, const char *what) {
    int row = 1;
    for (const char *q = c->t->data; q < c->p; q++) row += *q == '\n';
    free(c->s.p);
    fail(c->line, "this JSON is broken: %s (line %d of the JSON)", what, row);
}
static void json_space(Cut *c) {
    while (c->p < c->end && (*c->p == ' ' || *c->p == '\n' || *c->p == '\t' || *c->p == '\r')) c->p++;
}
static void json_piece(Cut *c) { // what is in s becomes a piece
    lP_add(c->out, t_new(c->s.p, c->s.len));
    c->s.len = 0;
}
static int json_hex(Cut *c) {
    int v = 0;
    for (int i = 0; i < 4; i++) {
        char x = c->p < c->end ? *c->p++ : 0;
        int d = x >= '0' && x <= '9' ? x - '0' : x >= 'a' && x <= 'f' ? x - 'a' + 10 : x >= 'A' && x <= 'F' ? x - 'A' + 10 : -1;
        if (d < 0) json_fail(c, "\\u needs 4 digits after it");
        v = v * 16 + d;
    }
    return v;
}
static void json_string(Cut *c, char kind) {
    sh(&c->s, &kind, 1);
    c->p++;
    for (;;) {
        const char *q = c->p;
        while (q < c->end && *q != '"' && *q != '\\' && (unsigned char)*q >= 32) q++;
        sh(&c->s, c->p, (size_t)(q - c->p));
        c->p = q;
        if (q == c->end) json_fail(c, "a text is never closed");
        if ((unsigned char)*q < 32) json_fail(c, "a text goes on after the end of its line");
        c->p++;
        if (*q == '"') break;
        char x = c->p < c->end ? *c->p++ : 0;
        const char *from = "\"\\/bfnrt", *to = "\"\\/\b\f\n\r\t", *k = x ? strchr(from, x) : NULL;
        if (k) sh(&c->s, to + (k - from), 1);
        else if (x == 'u') {
            uint32_t u = (uint32_t)json_hex(c);
            if (u >= 0xD800 && u < 0xDC00 && c->end - c->p >= 6 && c->p[0] == '\\' && c->p[1] == 'u') {
                const char *back = c->p;
                c->p += 2;
                uint32_t low = (uint32_t)json_hex(c);
                if (low >= 0xDC00 && low < 0xE000) u = 0x10000 + ((u - 0xD800) << 10) + (low - 0xDC00);
                else c->p = back;
            }
            if (u >= 0xD800 && u < 0xE000) u = 0xFFFD;
            char b[4];
            int n = 0;
            if (u < 0x80) b[n++] = (char)u;
            else if (u < 0x800) b[n++] = (char)(0xC0 | u >> 6), b[n++] = (char)(0x80 | (u & 63));
            else if (u < 0x10000) b[n++] = (char)(0xE0 | u >> 12), b[n++] = (char)(0x80 | (u >> 6 & 63)), b[n++] = (char)(0x80 | (u & 63));
            else b[n++] = (char)(0xF0 | u >> 18), b[n++] = (char)(0x80 | (u >> 12 & 63)), b[n++] = (char)(0x80 | (u >> 6 & 63)), b[n++] = (char)(0x80 | (u & 63));
            sh(&c->s, b, (size_t)n);
        } else json_fail(c, "\\ must be followed by one of \" \\ / b f n r t u");
    }
    json_piece(c);
}
static void json_value(Cut *c) {
    json_space(c);
    if (c->p == c->end) json_fail(c, "it stops too early");
    char x = *c->p;
    if (x == '{' || x == '[') {
        if (++c->depth > 500) json_fail(c, "too many levels");
        char close = x == '{' ? '}' : ']';
        sh(&c->s, &x, 1);
        json_piece(c);
        c->p++;
        json_space(c);
        if (c->p < c->end && *c->p == close) c->p++;
        else
            for (;;) {
                if (x == '{') {
                    json_space(c);
                    if (c->p == c->end || *c->p != '"') json_fail(c, "a name between \" \" is missing");
                    json_string(c, 'k');
                    json_space(c);
                    if (c->p == c->end || *c->p != ':') json_fail(c, "a `:` is missing after a name");
                    c->p++;
                }
                json_value(c);
                json_space(c);
                if (c->p < c->end && *c->p == ',') {
                    c->p++;
                    continue;
                }
                if (c->p < c->end && *c->p == close) {
                    c->p++;
                    break;
                }
                json_fail(c, x == '{' ? "a `,` or a `}` is missing" : "a `,` or a `]` is missing");
            }
        SH(&c->s, "]");
        json_piece(c);
        c->depth--;
        return;
    }
    if (x == '"') {
        json_string(c, 's');
        return;
    }
    size_t left = (size_t)(c->end - c->p);
    static const char *const words[] = {"true", "false", "null"};
    for (int i = 0; i < 3; i++) {
        size_t n = strlen(words[i]);
        if (left < n || memcmp(c->p, words[i], n)) continue;
        sh(&c->s, i == 2 ? "0" : "b", 1);
        sh(&c->s, words[i], n);
        json_piece(c);
        c->p += n;
        return;
    }
    const char *q = c->p;
    int digits = 0;
    if (q < c->end && *q == '-') q++;
    while (q < c->end && *q >= '0' && *q <= '9') q++, digits++;
    if (digits && q < c->end && *q == '.') q++;
    while (digits && q < c->end && ((*q >= '0' && *q <= '9') || *q == 'e' || *q == 'E' || ((*q == '+' || *q == '-') && (q[-1] == 'e' || q[-1] == 'E')))) q++;
    if (!digits) json_fail(c, "a value is missing, or a text without \" \"");
    SH(&c->s, "n");
    sh(&c->s, c->p, (size_t)(q - c->p));
    json_piece(c);
    c->p = q;
}
static ListP *json_cut(Text *t, int line) {
    Cut c = {t, t->data, t->data + t->len, lP_new(16), {0}, line, 0};
    if (t->len >= 3 && !memcmp(t->data, "\xEF\xBB\xBF", 3)) c.p += 3;
    json_value(&c);
    json_space(&c);
    if (c.p != c.end) json_fail(&c, "there is something after the end");
    free(c.s.p);
    KEEP(t);
    return c.out;
}

static TLS int json_lost; // JSON has no infinity: it became null
static void json_put(Show *s, const void *slot, const Type *t, int depth, int line) {
    char b[40];
    Val v;
    if (t->kind == K_BOOL || t->kind == K_INT) {
        show(s, slot, t, 0);
        return;
    }
    memcpy(&v, slot, 8);
    if (depth > 500) {
        free(s->p);
        fail(line, "this value contains itself, it can't become JSON");
    }
    switch (t->kind) {
    case K_DEC:
        if (!isfinite(v.f)) {
            SH(s, "null");
            json_lost = 1;
        } else if (v.f == floor(v.f) && fabs(v.f) < 1e15) sh(s, b, fmt_dec(b, v.f));
        else {
            int n = snprintf(b, sizeof b, "%.15g", v.f); // the shortest that comes back the same
            if (strtod(b, NULL) != v.f) n = snprintf(b, sizeof b, "%.16g", v.f);
            if (strtod(b, NULL) != v.f) n = snprintf(b, sizeof b, "%.17g", v.f);
            sh(s, b, (size_t)n);
        }
        break;
    case K_TEXT: {
        Text *x = v.p;
        SH(s, "\"");
        for (int64_t i = 0, from = 0; i <= x->len; i++) {
            unsigned char c = i < x->len ? (unsigned char)x->data[i] : '"';
            if (c >= 32 && c != '"' && c != '\\') continue;
            sh(s, x->data + from, (size_t)(i - from));
            from = i + 1;
            if (i == x->len) break;
            if (c == '\n') SH(s, "\\n");
            else if (c == '\t') SH(s, "\\t");
            else if (c == '\r') SH(s, "\\r");
            else if (c < 32) sh(s, b, (size_t)snprintf(b, sizeof b, "\\u%04x", c));
            else {
                b[0] = '\\';
                b[1] = (char)c;
                sh(s, b, 2);
            }
        }
        SH(s, "\"");
        break;
    }
    case K_LIST: {
        ListP *l = v.p;
        SH(s, "[");
        for (int64_t i = 0; i < l->len; i++) {
            if (i) SH(s, ", ");
            json_put(s, (const char *)l->data + (size_t)i * slot_size(t->a), t->a, depth + 1, line);
        }
        SH(s, "]");
        break;
    }
    case K_MAP: {
        Map *m = v.p;
        int first = 1;
        SH(s, "{");
        for (int64_t i = 0; i < m->used; i++) {
            if (!m->items[i].live) continue;
            if (!first) SH(s, ", ");
            first = 0;
            if (t->a->kind == K_INT) {
                SH(s, "\"");
                show(s, &m->items[i].key, t->a, 0);
                SH(s, "\"");
            } else json_put(s, &m->items[i].key, t->a, depth + 1, line);
            SH(s, ": ");
            json_put(s, &m->items[i].val, t->b, depth + 1, line);
        }
        SH(s, "}");
        break;
    }
    default:
        SH(s, "{");
        for (int i = 0; i < t->fields; i++) {
            if (i) SH(s, ", ");
            SH(s, "\"");
            sh(s, t->names[i], strlen(t->names[i]));
            SH(s, "\": ");
            json_put(s, (const char *)v.p + t->offsets[i], t->types[i], depth + 1, line);
        }
        SH(s, "}");
    }
}
static Text *json_show(Val v, const Type *t, int line) {
    Show s = {0};
    if (t->kind == K_BOOL) {
        uint8_t b = (uint8_t)v.i;
        json_put(&s, &b, t, 0, line);
    } else json_put(&s, &v, t, 0, line);
    Text *r = t_new(s.p, s.len);
    free(s.p);
    return r;
}

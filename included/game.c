
// ---------------------------------------------------------------- game: what is the same everywhere
// Everything is drawn in memory, then the system only shows the result. `COLIBRI_NO_WINDOW=60`
// draws 60 images without a window, for the tests.

enum { KEYS = 47 };
static const char *const key_names[KEYS] = {
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z",
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "left", "right", "up", "down", "space", "enter", "escape", "tab", "backspace", "shift", "ctrl"};
enum { KEY_LEFT = 36, KEY_RIGHT, KEY_UP, KEY_DOWN, KEY_SPACE, KEY_ENTER, KEY_ESCAPE, KEY_TAB, KEY_BACKSPACE, KEY_SHIFT, KEY_CTRL };
static struct {
    int open, closed, w, h, scale; // scale: real points for one point of the program
    int pw, ph;                    // the real size
    uint32_t *px;                  // blue, green, red, nothing
    uint8_t down[KEYS], hit[KEYS];
    int mouse_x, mouse_y, mouse_down, clicked;
    int hidden, left; // without a window: images left
    double next;
} game;

static int key_of_letter(uint32_t c) {
    if (c >= 'a' && c <= 'z') return (int)c - 'a';
    if (c >= 'A' && c <= 'Z') return (int)c - 'A';
    if (c >= '0' && c <= '9') return (int)c - '0' + 26;
    return -1;
}
static void game_event_key(int k, int down) {
    if (k < 0) return;
    if (down && !game.down[k]) game.hit[k] = 1;
    game.down[k] = (uint8_t)down;
}
static void game_event_mouse(int down) {
    if (down && !game.mouse_down) game.clicked = 1;
    game.mouse_down = down;
}
static void sys_open(const char *title, int line);
static void sys_events(void);
static void sys_show(void);
static void sys_close(void);
static void sys_sound(const char *file, int line);

static void game_need(int line) {
    if (!game.open) fail(line, "open the window first: game.open(\"My game\")");
}
static void game_open(Text *title, int64_t w, int64_t h, int line) {
    if (game.open) fail(line, "the window is already open");
    if (w < 1 || h < 1 || w > 8192 || h > 8192) fail(line, "a window can't have the size %lld x %lld", (long long)w, (long long)h);
    char t[300];
    snprintf(t, sizeof t, "%.*s", (int)(title->len > 290 ? 290 : title->len), title->data);
    game.w = (int)w;
    game.h = (int)h;
    game.scale = 1;
    const char *hidden = getenv("COLIBRI_NO_WINDOW");
    if (hidden) {
        game.hidden = 1;
        game.left = atoi(hidden);
    } else sys_open(t, line);
    game.pw = game.w * game.scale;
    game.ph = game.h * game.scale;
    game.px = calloc((size_t)game.pw * (size_t)game.ph, 4);
    if (!game.px) out_of_memory();
    game.open = 1;
    game.next = now_seconds();
}
static uint8_t game_running(int line) {
    game_need(line);
    out_flush();
    memset(game.hit, 0, sizeof game.hit);
    game.clicked = 0;
    if (game.hidden) return game.left-- > 0;
    if (!game.closed) sys_show();
    sys_events();
    game.next += 1.0 / 60;
    double left = game.next - now_seconds();
    if (left > 0) {
        wait_seconds(left);
        sys_events(); // what happened meanwhile
    } else if (left < -0.25) game.next = now_seconds(); // too slow: don't try to catch up
    return !game.closed;
}
static void game_close(int line) {
    game_need(line);
    if (!game.hidden) sys_close();
    game.closed = 1;
}

// ---------------------------------------------------------------- game: drawing

typedef struct {
    uint32_t rgb;
    int a; // 0 to 255
} Paint;
static Paint game_paint(Text *t, int line) {
    static const struct {
        const char *name;
        uint32_t rgb;
    } names[] = {{"black", 0x000000}, {"white", 0xffffff}, {"red", 0xff4d4d}, {"green", 0x2ecc71}, {"blue", 0x3b82f6}, {"yellow", 0xffd93d},
                 {"orange", 0xff9f43}, {"pink", 0xff6bb5}, {"purple", 0x9b5de5}, {"cyan", 0x22d3ee}, {"gray", 0x8b949e}, {"brown", 0x8d5a34}};
    for (size_t i = 0; i < sizeof names / sizeof *names; i++)
        if (strlen(names[i].name) == (size_t)t->len && !memcmp(names[i].name, t->data, (size_t)t->len)) return (Paint){names[i].rgb, 255};
    if ((t->len == 7 || t->len == 9) && t->data[0] == '#') {
        uint32_t v = 0;
        int64_t i = 1;
        for (; i < t->len; i++) {
            char c = t->data[i];
            int d = c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1;
            if (d < 0) break;
            v = v << 4 | (uint32_t)d;
        }
        if (i == t->len) return t->len == 7 ? (Paint){v, 255} : (Paint){v >> 8, (int)(v & 255)};
    }
    fail(line, "\"%.*s\" is not a color (try red, or \"#ff8800\")", (int)(t->len > 40 ? 40 : t->len), t->data);
}
INLINE void game_blend(uint32_t *p, uint32_t rgb, int a) { // a: 0 to 255
    if (a >= 255) {
        *p = rgb;
        return;
    }
    uint32_t o = *p, k = (uint32_t)(a + (a >> 7)), n = 256 - k;
    *p = ((((o & 0xff00ff) * n + (rgb & 0xff00ff) * k) >> 8) & 0xff00ff) | ((((o & 0xff00) * n + (rgb & 0xff00) * k) >> 8) & 0xff00);
}
static double game_limit(double v) { return v < -1e6 ? -1e6 : v > 1e6 ? 1e6 : v == v ? v : 0; } // what is so far is never seen
static int game_cut(double v, int most) { return v < 0 ? 0 : v > most ? most : (int)v; }

static void game_clear(Text *paint, int line) {
    game_need(line);
    uint32_t c = game_paint(paint, line).rgb;
    for (size_t i = 0, n = (size_t)game.pw * (size_t)game.ph; i < n; i++) game.px[i] = c;
}
static void game_rect(double x, double y, double w, double h, Text *paint, int line) {
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale;
    x = game_limit(x) * s, y = game_limit(y) * s, w = game_limit(w) * s, h = game_limit(h) * s;
    int x0 = game_cut(floor(x + .5), game.pw), x1 = game_cut(floor(x + w + .5), game.pw);
    int y0 = game_cut(floor(y + .5), game.ph), y1 = game_cut(floor(y + h + .5), game.ph);
    for (int j = y0; j < y1; j++)
        for (int i = x0; i < x1; i++) game_blend(&game.px[(size_t)j * (size_t)game.pw + (size_t)i], c.rgb, c.a);
}
// A whole picture made by the program, stretched to the window.
static void game_pixels(ListI *l, int64_t w, int64_t h, int line) {
    game_need(line);
    if (w < 1 || h < 1 || w > 8192 || h > 8192) fail(line, "a picture can't have the size %lld x %lld", (long long)w, (long long)h);
    if (l->len != w * h)
        fail(line, "a picture of %lld x %lld needs %lld colors, but this list has %lld", (long long)w, (long long)h, (long long)(w * h), (long long)l->len);
    for (int y = 0, before = -1; y < game.ph; y++) {
        uint32_t *to = game.px + (size_t)y * (size_t)game.pw;
        int row = (int)((int64_t)y * h / game.ph);
        if (row == before) memcpy(to, to - game.pw, (size_t)game.pw * 4);
        else {
            const int64_t *from = l->data + (int64_t)row * w;
            uint64_t step = ((uint64_t)w << 32) / (uint64_t)game.pw, at = step / 2; // the middle of each point
            for (int x = 0; x < game.pw; x++, at += step) to[x] = (uint32_t)from[at >> 32] & 0xffffff;
        }
        before = row;
    }
    KEEP(l);
}
static void game_circle(double x, double y, double r, Text *paint, int line) {
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale;
    x = game_limit(x) * s, y = game_limit(y) * s, r = game_limit(r) * s;
    if (r <= 0) return;
    int y0 = game_cut(floor(y - r - 1), game.ph), y1 = game_cut(ceil(y + r + 1), game.ph);
    for (int j = y0; j < y1; j++) {
        double dy = j + .5 - y, away = (r + 1) * (r + 1) - dy * dy, close_to = (r - 1) * (r - 1) - dy * dy;
        if (away <= 0) continue;
        double half = sqrt(away), full = r > 1 && close_to > 0 ? sqrt(close_to) : -1;
        int x0 = game_cut(floor(x - half), game.pw), x1 = game_cut(ceil(x + half), game.pw);
        for (int i = x0; i < x1; i++) {
            double dx = fabs(i + .5 - x), k = dx < full ? 1 : r - sqrt(dx * dx + dy * dy) + .5; // soft edge
            if (k > 0) game_blend(&game.px[(size_t)j * (size_t)game.pw + (size_t)i], c.rgb, k >= 1 ? c.a : (int)(k * c.a));
        }
    }
}
// The distance from a point to a line that goes from a to b.
INLINE double game_far(double x, double y, double ax, double ay, double bx, double by) {
    double dx = bx - ax, dy = by - ay, l = dx * dx + dy * dy, t = l > 0 ? ((x - ax) * dx + (y - ay) * dy) / l : 0;
    t = t < 0 ? 0 : t > 1 ? 1 : t;
    dx = x - ax - t * dx;
    dy = y - ay - t * dy;
    return sqrt(dx * dx + dy * dy);
}
static void game_line(double ax, double ay, double bx, double by, Text *paint, double thick, int line) {
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale, r = game_limit(thick) * s / 2;
    ax = game_limit(ax) * s, ay = game_limit(ay) * s, bx = game_limit(bx) * s, by = game_limit(by) * s;
    if (r <= 0) return;
    int y0 = game_cut(floor(fmin(ay, by) - r - 1), game.ph), y1 = game_cut(ceil(fmax(ay, by) + r + 1), game.ph);
    for (int j = y0; j < y1; j++) {
        // the part of this row that is near the line
        double lo = fmin(ax, bx), hi = fmax(ax, bx), dy = by - ay;
        if (fabs(dy) > 1e-9) {
            double slope = (bx - ax) / dy, more = (r + 2) * sqrt(1 + slope * slope), m = ax + (j + .5 - ay) * slope;
            lo = fmax(lo, m - more);
            hi = fmin(hi, m + more);
        }
        int x0 = game_cut(floor(lo - r - 1), game.pw), x1 = game_cut(ceil(hi + r + 1), game.pw);
        for (int i = x0; i < x1; i++) {
            double k = r - game_far(i + .5, j + .5, ax, ay, bx, by) + .5;
            if (k > 0) game_blend(&game.px[(size_t)j * (size_t)game.pw + (size_t)i], c.rgb, k >= 1 ? c.a : (int)(k * c.a));
        }
    }
}
static Text *game_pixel(double x, double y, int line) {
    game_need(line);
    char b[16] = "#000000";
    if (x >= 0 && y >= 0 && x < game.w && y < game.h)
        snprintf(b, sizeof b, "#%06x", (unsigned)(game.px[(size_t)((int)y * game.scale) * (size_t)game.pw + (size_t)((int)x * game.scale)] & 0xffffff));
    return t_new(b, 7);
}

// ---------------------------------------------------------------- game: letters
// Each letter is drawn with a round pen. Two signs for a point: x then y (0 to 9, a = 10, b = 11...),
// capitals go from y = 0 to c, small letters start at 4. `~` is a curve, `@` a closed one.
static const char *const game_letters[95] = {
    "", "00 08 0c 0c", "00 03 30 33", "20 1c 60 5c 04 74 08 78", "~82 80 00 06 86 8c 0c 0a =4/ 4d", "80 0c @00 30 34 04 @58 88 8c 5c",
    "~8c 15 10 50 54 08 0c 6c 87", "00 03", "~30 03 09 3c", "~00 33 39 0c", "31 37 02 66 62 06", "34 3a 07 67", "1c 0e", "07 57", "0c 0c",
    "60 0c", // space to /
    "@00 70 7c 0c", "=03 30 3c", "~03 00 70 75 0c =0c 7c", "~02 00 70 76 36 ~36 76 7c 0c 0a", "=5c 50 08 78", "=70 10 05 ~05 14 74 7c 0c 0a",
    "~61 50 00 08 @05 75 7c 0c", "=00 70 2c", "@10 60 66 16 @06 76 7c 0c", "@00 70 77 07 ~74 7c 2c 1b", // digits
    "05 05 0c 0c", "15 15 1c 0e", "=64 08 6c", "06 66 0a 6a", "=04 68 0c", "~02 00 60 65 36 38 =3c 3c", "~9c 0e 00 b0 b9 86 @35 75 79 39",
    "=0c 40 8c =28 68", "=00 0c ~00 30 70 76 36 06 ~06 46 86 8c 4c 0c", "~82 70 00 0c 7c 8a", "=00 0c ~00 30 80 8c 3c 0c", "=70 00 0c 7c =06 56",
    "=70 00 0c =06 56", "~82 70 00 0c 8c 87 =87 57", "00 0c 80 8c 06 86", "00 0c", "~60 67 6c 0c 09", "00 0c 80 07 34 8c", "=00 0c 7c",
    "=0c 00 58 a0 ac", "=0c 00 8c 80", "@00 90 9c 0c", "=0c 00 ~00 40 80 87 47 07", "@00 90 9c 0c =69 9d", "=0c 00 ~00 40 80 86 46 06 =46 8c",
    "~82 80 00 06 86 8c 0c 0a", "00 80 40 4c", "~00 07 0c 8c 87 80", "=00 4c 80", "=00 3c 62 9c c0", "00 8c 80 0c", "=00 46 80 =46 4c",
    "=00 80 0c 8c", "=30 00 0c 3c", "00 6c", "=00 30 3c 0c", "=03 30 63", "0e 7e", "00 22", // capitals
    "@04 74 7c 0c =74 7c", "=00 0c @04 74 7c 0c", "~76 64 04 0c 6c 7a", "=70 7c @04 74 7c 0c", "=08 78 ~78 74 04 0c 6c 7a", "~50 20 25 2c =04 54",
    "@04 74 7c 0c ~74 7c 7g 0g 0e", "=00 0c ~07 04 74 78 7c", "04 0c 01 01", "~34 3d 3g 0g =31 31", "00 0c 64 09 27 7c", "00 0c",
    "=04 0c ~07 04 54 58 5c ~57 54 a4 a8 ac", "=04 0c ~07 04 74 78 7c", "@04 74 7c 0c", "=04 0g @04 74 7c 0c", "=74 7g @04 74 7c 0c",
    "=04 0c ~08 04 54", "~66 64 04 08 68 6c 0c 0a", "~20 28 2c 5c =04 54", "~04 08 0c 7c 78 =74 7c", "=04 3c 64", "=04 2c 55 8c a4", "04 6c 64 0c",
    "04 3c 64 1g", "=04 64 0c 6c", "~40 20 26 06 ~06 26 2c 4c", "00 0e", "~00 20 26 46 ~46 26 2c 0c", "~08 14 5a 66"};
// letters with something on top (or below): the plain letter, then ' ` ^ : , ~ or o
static const char *const game_accents =
    "\xC3\x80" "A`\xC3\x81" "A'\xC3\x82" "A^\xC3\x83" "A~\xC3\x84" "A:\xC3\x85" "Ao\xC3\x87" "C,\xC3\x88" "E`\xC3\x89" "E'\xC3\x8A" "E^\xC3\x8B" "E:"
    "\xC3\x8C" "I`\xC3\x8D" "I'\xC3\x8E" "I^\xC3\x8F" "I:\xC3\x91" "N~\xC3\x92" "O`\xC3\x93" "O'\xC3\x94" "O^\xC3\x95" "O~\xC3\x96" "O:\xC3\x99" "U`"
    "\xC3\x9A" "U'\xC3\x9B" "U^\xC3\x9C" "U:\xC3\x9D" "Y'\xC3\xA0" "a`\xC3\xA1" "a'\xC3\xA2" "a^\xC3\xA3" "a~\xC3\xA4" "a:\xC3\xA5" "ao\xC3\xA7" "c,"
    "\xC3\xA8" "e`\xC3\xA9" "e'\xC3\xAA" "e^\xC3\xAB" "e:\xC3\xAC" "i`\xC3\xAD" "i'\xC3\xAE" "i^\xC3\xAF" "i:\xC3\xB1" "n~\xC3\xB2" "o`\xC3\xB3" "o'"
    "\xC3\xB4" "o^\xC3\xB5" "o~\xC3\xB6" "o:\xC3\xB9" "u`\xC3\xBA" "u'\xC3\xBB" "u^\xC3\xBC" "u:\xC3\xBD" "y'\xC3\xBF" "y:";

typedef struct {
    float ax, ay, bx, by;
} Seg;
typedef struct {
    int n;
    float w; // up to the right side of the letter
    Seg s[160];
} Glyph;
static void glyph_line(Glyph *g, double ax, double ay, double bx, double by) {
    if (g->n < 160) g->s[g->n++] = (Seg){(float)ax, (float)ay, (float)bx, (float)by};
}
static double glyph_digit(char c) { return c == '/' ? -1 : c >= 'a' ? c - 'a' + 10 : c - '0'; }
static void glyph_stroke(Glyph *g, char kind, double (*p)[2], int n) {
    if (kind == ' ') // points two by two
        for (int i = 0; i + 1 < n; i += 2) glyph_line(g, p[i][0], p[i][1], p[i + 1][0], p[i + 1][1]);
    else if (kind == '=')
        for (int i = 0; i < n - (n > 1); i++) glyph_line(g, p[i][0], p[i][1], p[i + (n > 1)][0], p[i + (n > 1)][1]);
    else { // each point pulls the curve between the middles of its two sides
        int closed = kind == '@';
        for (int i = closed ? 0 : 1; i < (closed ? n : n - 1); i++) {
            double *b = p[i], *a = p[(i + n - 1) % n], *c = p[(i + 1) % n], q[2][2];
            for (int k = 0; k < 2; k++) {
                q[0][k] = !closed && i == 1 ? a[k] : (a[k] + b[k]) / 2;
                q[1][k] = !closed && i == n - 2 ? c[k] : (b[k] + c[k]) / 2;
            }
            double x = q[0][0], y = q[0][1];
            for (int k = 1; k <= 6; k++) {
                double t = k / 6.0, u = 1 - t;
                double nx = u * u * q[0][0] + 2 * u * t * b[0] + t * t * q[1][0], ny = u * u * q[0][1] + 2 * u * t * b[1] + t * t * q[1][1];
                glyph_line(g, x, y, nx, ny);
                x = nx, y = ny;
            }
        }
    }
}
static void glyph_add(Glyph *g, const char *d, double dx, double dy) {
    double p[16][2];
    int n = 0;
    char kind = ' ';
    for (;; d++) {
        if (!*d || *d == '~' || *d == '@' || *d == '=') {
            if (n) glyph_stroke(g, kind, p, n);
            n = 0;
            if (!*d) return;
            kind = *d;
        } else if (*d != ' ' && n < 16) {
            p[n][0] = glyph_digit(d[0]) + dx;
            p[n++][1] = glyph_digit(d[1]) + dy;
            d++;
        }
    }
}
// Reads one letter at *p.
static Glyph glyph_read(const char **p, const char *end) {
    Glyph g = {0};
    const char *s = *p, *e = s + 1;
    while (e < end && (*e & 0xC0) == 0x80) e++;
    *p = e;
    unsigned char c = (unsigned char)*s;
    if (c == ' ' || c == '\t') {
        g.w = c == ' ' ? 4 : 20;
        return g;
    }
    char over = 0;
    if (e - s == 2)
        for (const char *a = game_accents; *a; a += 4)
            if (a[0] == s[0] && a[1] == s[1]) c = (unsigned char)a[2], over = a[3];
    if (c > 32 && c < 127) glyph_add(&g, c == 'i' && over ? "04 0c" : game_letters[c - 32], 0, 0);
    else glyph_add(&g, "=00 70 7c 0c 00", 0, 0); // a letter that we don't have
    for (int i = 0; i < g.n; i++) g.w = fmaxf(g.w, fmaxf(g.s[i].ax, g.s[i].bx));
    if (over) {
        double m = g.w / 2 - 3, up = c < 'a' ? -4 : 0;
        if (over == ',') glyph_add(&g, "~3c 5d 5g 2f", m, 0);
        else glyph_add(&g, over == '\'' ? "22 40" : over == '`' ? "42 20" : over == '^' ? "=12 30 52" : over == ':' ? "11 11 51 51" : over == 'o' ? "@1/ 5/ 52 12" : "~12 2/ 43 50", m, up);
    }
    return g;
}
static double game_text_width(Text *t, double size, int line) {
    (void)line;
    double u = size / 17, x = 0, most = 0;
    for (const char *p = t->data, *end = p + t->len; p < end;) {
        if (*p == '\n') {
            p++;
            x = 0;
            continue;
        }
        x += (glyph_read(&p, end).w + 3) * u;
        most = fmax(most, x - u);
    }
    return most;
}
static void game_text(Text *t, double x, double y, Text *paint, double size, int line) {
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale, u = game_limit(size) * s / 17, r = fmax(u * .85, .55), left = x = game_limit(x) * s + u;
    y = game_limit(y) * s + u * 2;
    if (!(size > 0)) return;
    for (const char *p = t->data, *end = p + t->len; p < end;) {
        if (*p == '\n') {
            p++;
            x = left;
            y += u * 21;
            continue;
        }
        Glyph g = glyph_read(&p, end);
        int x0 = game_cut(floor(x - r - 1), game.pw), x1 = game_cut(ceil(x + g.w * u + r + 1), game.pw);
        int y0 = game_cut(floor(y - 6 * u - r - 1), game.ph), y1 = game_cut(ceil(y + 16 * u + r + 1), game.ph);
        for (int j = y0; j < y1; j++) {
            Seg close_to[160]; // only the lines of the pen that this row can touch
            int n = 0;
            for (int k = 0; k < g.n; k++) {
                Seg q = {(float)(x + g.s[k].ax * u), (float)(y + g.s[k].ay * u), (float)(x + g.s[k].bx * u), (float)(y + g.s[k].by * u)};
                if (fminf(q.ay, q.by) - r - 1 < j + .5 && fmaxf(q.ay, q.by) + r + 1 > j + .5) close_to[n++] = q;
            }
            for (int i = x0; n && i < x1; i++) {
                double best = 1e9;
                for (int k = 0; k < n; k++) best = fmin(best, game_far(i + .5, j + .5, close_to[k].ax, close_to[k].ay, close_to[k].bx, close_to[k].by));
                double k = r - best + .5;
                if (k > 0) game_blend(&game.px[(size_t)j * (size_t)game.pw + (size_t)i], c.rgb, k >= 1 ? c.a : (int)(k * c.a));
            }
        }
        x += (g.w + 3) * u;
    }
}

// ---------------------------------------------------------------- game: pictures (PNG)

typedef struct {
    const uint8_t *p, *end;
    uint32_t bits;
    int have, bad;
} Bits;
static uint32_t bits_get(Bits *b, int n) {
    while (b->have < n) {
        if (b->p == b->end) {
            b->bad = 1;
            return 0;
        }
        b->bits |= (uint32_t)*b->p++ << b->have;
        b->have += 8;
    }
    uint32_t v = b->bits & ((1u << n) - 1);
    b->bits >>= n;
    b->have -= n;
    return v;
}
typedef struct {
    uint16_t count[16], symbol[288];
} Huff;
static void huff_make(Huff *h, const uint8_t *len, int n) {
    uint16_t at[16] = {0};
    memset(h->count, 0, sizeof h->count);
    for (int i = 0; i < n; i++) h->count[len[i]]++;
    h->count[0] = 0;
    for (int i = 1; i < 15; i++) at[i + 1] = (uint16_t)(at[i] + h->count[i]);
    for (int i = 0; i < n; i++)
        if (len[i]) h->symbol[at[len[i]]++] = (uint16_t)i;
}
static int huff_get(Bits *b, const Huff *h) {
    int code = 0, first = 0, index = 0;
    for (int i = 1; i < 16; i++) {
        code |= (int)bits_get(b, 1);
        if (b->bad) return -1;
        int n = h->count[i];
        if (code - n < first) return h->symbol[index + (code - first)];
        index += n;
        first = (first + n) << 1;
        code <<= 1;
    }
    b->bad = 1;
    return -1;
}
static int inflate(Bits *b, uint8_t *out, size_t size) { // exactly `size` bytes, or 0
    static const uint16_t lbase[] = {3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258};
    static const uint8_t lmore[] = {0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
    static const uint16_t dbase[] = {1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577};
    static const uint8_t dmore[] = {0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13};
    static const uint8_t order[] = {16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15};
    size_t n = 0;
    for (int last = 0; !last;) {
        last = (int)bits_get(b, 1);
        int kind = (int)bits_get(b, 2);
        if (b->bad || kind == 3) return 0;
        if (kind == 0) {
            b->bits = 0, b->have = 0;
            if (b->end - b->p < 4) return 0;
            size_t k = (size_t)b->p[0] | (size_t)b->p[1] << 8;
            b->p += 4;
            if ((size_t)(b->end - b->p) < k || size - n < k) return 0;
            memcpy(out + n, b->p, k);
            b->p += k;
            n += k;
            continue;
        }
        Huff l, d;
        uint8_t len[320] = {0};
        if (kind == 1) {
            for (int i = 0; i < 288; i++) len[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
            huff_make(&l, len, 288);
            memset(len, 5, 30);
            huff_make(&d, len, 30);
        } else {
            int nl = (int)bits_get(b, 5) + 257, nd = (int)bits_get(b, 5) + 1, nc = (int)bits_get(b, 4) + 4;
            if (nl > 286 || nd > 30) return 0;
            for (int i = 0; i < nc; i++) len[order[i]] = (uint8_t)bits_get(b, 3);
            huff_make(&l, len, 19);
            memset(len, 0, sizeof len);
            for (int i = 0; i < nl + nd;) {
                int s = huff_get(b, &l), rep, v = 0;
                if (s < 0) return 0;
                if (s < 16) {
                    len[i++] = (uint8_t)s;
                    continue;
                }
                if (s == 16) {
                    if (!i) return 0;
                    v = len[i - 1];
                    rep = 3 + (int)bits_get(b, 2);
                } else rep = s == 17 ? 3 + (int)bits_get(b, 3) : 11 + (int)bits_get(b, 7);
                if (i + rep > nl + nd) return 0;
                while (rep--) len[i++] = (uint8_t)v;
            }
            huff_make(&l, len, nl);
            huff_make(&d, len + nl, nd);
        }
        for (;;) {
            int s = huff_get(b, &l);
            if (s < 0) return 0;
            if (s == 256) break;
            if (s < 256) {
                if (n == size) return 0;
                out[n++] = (uint8_t)s;
                continue;
            }
            s -= 257;
            if (s >= 29) return 0;
            size_t k = lbase[s] + bits_get(b, lmore[s]);
            s = huff_get(b, &d);
            if (s < 0 || s >= 30) return 0;
            size_t away = dbase[s] + bits_get(b, dmore[s]);
            if (b->bad || away > n || k > size - n) return 0;
            for (; k; k--, n++) out[n] = out[n - away];
        }
    }
    return n == size;
}

typedef struct Picture {
    char *name;
    int w, h;
    uint32_t *px; // with the opacity in the high bits
    struct Picture *next;
} Picture;
static Picture *pictures;

static uint32_t png_u32(const uint8_t *p) { return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3]; }
static const char *png_read(const uint8_t *d, size_t size, Picture *pic) { // NULL, or what is wrong
    if (size < 33 || memcmp(d, "\x89PNG\r\n\x1a\n", 8)) return "it is not a PNG picture";
    uint32_t w = png_u32(d + 16), h = png_u32(d + 20), palette[256];
    int depth = d[24], kind = d[25];
    int parts = kind == 0 || kind == 3 ? 1 : kind == 2 ? 3 : kind == 4 ? 2 : kind == 6 ? 4 : 0;
    if (d[28]) return "save it without \"interlace\"";
    if (!parts || !w || !h || w > 16384 || h > 16384 || !(depth == 8 || depth == 16 || ((kind == 0 || kind == 3) && (depth == 1 || depth == 2 || depth == 4))))
        return "this kind of PNG is not known";
    for (int i = 0; i < 256; i++) palette[i] = 0xff000000;
    uint8_t *z = malloc(size), *raw = NULL;
    if (!z) out_of_memory();
    size_t zn = 0;
    int64_t see_through = -1; // for pictures without opacity: a color that is not shown
    for (size_t at = 8; at + 12 <= size;) {
        size_t n = png_u32(d + at);
        const uint8_t *type = d + at + 4, *body = d + at + 8;
        if (n > size - at - 12) break;
        if (!memcmp(type, "IDAT", 4)) memcpy(z + zn, body, n), zn += n;
        else if (!memcmp(type, "PLTE", 4))
            for (size_t i = 0; i < n / 3 && i < 256; i++) palette[i] = 0xff000000 | (uint32_t)body[i * 3] << 16 | (uint32_t)body[i * 3 + 1] << 8 | body[i * 3 + 2];
        else if (!memcmp(type, "tRNS", 4) && kind == 3)
            for (size_t i = 0; i < n && i < 256; i++) palette[i] = (palette[i] & 0xffffff) | (uint32_t)body[i] << 24;
        else if (!memcmp(type, "tRNS", 4) && kind == 2 && n >= 6 && depth == 8) see_through = body[1] << 16 | body[3] << 8 | body[5];
        at += n + 12;
    }
    size_t step = ((size_t)parts * (size_t)depth + 7) / 8, row = ((size_t)w * (size_t)parts * (size_t)depth + 7) / 8, all = (row + 1) * h;
    raw = malloc(all);
    pic->px = malloc((size_t)w * h * 4);
    if (!raw || !pic->px) out_of_memory();
    Bits b = {.p = z + 2, .end = z + zn};
    int ok = zn > 2 && inflate(&b, raw, all);
    for (uint32_t y = 0; ok && y < h; y++) {
        uint8_t *r = raw + y * (row + 1), f = *r++, *up = y ? r - row - 1 : NULL;
        for (size_t i = 0; i < row; i++) {
            int a = i >= step ? r[i - step] : 0, u = up ? up[i] : 0, c = up && i >= step ? up[i - step] : 0, v = 0;
            if (f == 1) v = a;
            else if (f == 2) v = u;
            else if (f == 3) v = (a + u) / 2;
            else if (f == 4) {
                int p = a + u - c, pa = abs(p - a), pb = abs(p - u), pc = abs(p - c);
                v = pa <= pb && pa <= pc ? a : pb <= pc ? u : c;
            }
            r[i] = (uint8_t)(r[i] + v);
        }
        for (uint32_t x = 0; x < w; x++) {
            uint32_t v;
            if (depth < 8) {
                uint32_t s = (r[x * (uint32_t)depth / 8] >> (8 - depth - (int)(x * (uint32_t)depth % 8))) & ((1u << depth) - 1);
                v = kind == 3 ? palette[s] : 0xff000000 | (s * 255 / ((1u << depth) - 1)) * 0x10101;
            } else {
                size_t z8 = (size_t)depth / 8;
                const uint8_t *q = r + x * (size_t)parts * z8;
                if (kind == 3) v = palette[q[0]];
                else if (parts < 3) v = (parts == 2 ? (uint32_t)q[z8] << 24 : 0xff000000) | (uint32_t)q[0] * 0x10101;
                else {
                    v = (uint32_t)q[0] << 16 | (uint32_t)q[z8] << 8 | q[2 * z8];
                    v |= parts == 4 ? (uint32_t)q[3 * z8] << 24 : v == see_through ? 0 : 0xff000000;
                }
            }
            pic->px[(size_t)y * w + x] = v;
        }
    }
    free(raw);
    free(z);
    pic->w = (int)w;
    pic->h = (int)h;
    if (ok) return NULL;
    free(pic->px);
    return "it is damaged";
}
static Picture *game_picture(Text *file, int line) { // read once
    for (Picture *p = pictures; p; p = p->next)
        if (strlen(p->name) == (size_t)file->len && !memcmp(p->name, file->data, (size_t)file->len)) return p;
    Text *t = read_file(file, line);
    Picture new = {0};
    const char *bad = png_read((const uint8_t *)t->data, (size_t)t->len, &new);
    KEEP(t);
    if (bad) fail(line, "can't use the picture \"%.*s\": %s", (int)(file->len > 200 ? 200 : file->len), file->data, bad);
    Picture *p = malloc(sizeof *p);
    if (!p || !(new.name = calloc((size_t)file->len + 1, 1))) out_of_memory();
    memcpy(new.name, file->data, (size_t)file->len);
    new.next = pictures;
    *p = new;
    return pictures = p;
}
static int64_t game_image_size(Text *file, uint8_t wide, int line) { return wide ? game_picture(file, line)->w : game_picture(file, line)->h; }
static void game_image(Text *file, double x, double y, double scale, int line) {
    game_need(line);
    Picture *p = game_picture(file, line);
    double s = game.scale, k = game_limit(scale) * s;
    if (k <= 0) return;
    x = floor(game_limit(x) * s + .5), y = floor(game_limit(y) * s + .5);
    int x0 = game_cut(x, game.pw), x1 = game_cut(x + floor(p->w * k + .5), game.pw);
    int y0 = game_cut(y, game.ph), y1 = game_cut(y + floor(p->h * k + .5), game.ph);
    for (int j = y0; j < y1; j++) {
        int v = (int)((j + .5 - y) / k);
        if (v >= p->h) v = p->h - 1;
        for (int i = x0; i < x1; i++) {
            int u = (int)((i + .5 - x) / k);
            uint32_t c = p->px[(size_t)v * (size_t)p->w + (size_t)(u >= p->w ? p->w - 1 : u)];
            if (c >> 24) game_blend(&game.px[(size_t)j * (size_t)game.pw + (size_t)i], c & 0xffffff, (int)(c >> 24));
        }
    }
}

// ---------------------------------------------------------------- game: keys, mouse, sound

static uint8_t game_key(Text *name, uint8_t now, int line) {
    game_need(line);
    for (int i = 0; i < KEYS; i++)
        if (strlen(key_names[i]) == (size_t)name->len && !memcmp(key_names[i], name->data, (size_t)name->len)) return now ? game.hit[i] : game.down[i];
    fail(line, "the key \"%.*s\" doesn't exist (try left, right, up, down, space, enter, escape, or a letter)",
         (int)(name->len > 40 ? 40 : name->len), name->data);
}
static int64_t game_mouse(int64_t what, int line) {
    game_need(line);
    return what == 0 ? game.mouse_x : what == 1 ? game.mouse_y : what == 2 ? game.mouse_down : game.clicked;
}
static void game_sound(Text *file, int line) {
    char b[1000];
    if (path_kind(file) != 1 || file->len >= (int64_t)sizeof b) fail(line, "the sound \"%.*s\" doesn't exist", (int)(file->len > 200 ? 200 : file->len), file->data);
    memcpy(b, file->data, (size_t)file->len);
    b[file->len] = 0;
    if (!getenv("COLIBRI_NO_WINDOW")) sys_sound(b, line);
}
static void game_beep(double note, double seconds, int line) { // makes a small file, once for each note
    if (!(note >= 20 && note <= 20000)) fail(line, "a note is between 20 and 20000");
    if (!(seconds > 0)) return;
    if (seconds > 10) seconds = 10;
    if (getenv("COLIBRI_NO_WINDOW")) return;
    char b[900];
#ifdef _WIN32
    char dir[600];
    DWORD k = GetTempPathA(sizeof dir, dir);
    if (!k || k >= sizeof dir) return;
    int64_t who = GetCurrentProcessId();
#else
    const char *t = getenv("TMPDIR"), *dir = t && strlen(t) < 600 ? t : "/tmp";
    int64_t who = getuid();
#endif
    snprintf(b, sizeof b, "%s/colibri-beep-%lld-%d-%d.wav", dir, (long long)who, (int)note, (int)(seconds * 1000));
    FILE *f = fopen(b, "rb");
    if (!f) {
        f = fopen(b, "wb");
        if (!f) return;
        uint32_t n = (uint32_t)(seconds * 22050);
#define LE4(v) (uint8_t)(v), (uint8_t)((v) >> 8), (uint8_t)((v) >> 16), (uint8_t)((v) >> 24)
        uint8_t head[44] = {'R', 'I', 'F', 'F', LE4(36 + n * 2), 'W', 'A', 'V', 'E', 'f', 'm', 't', ' ', 16, 0, 0, 0, 1, 0, 1, 0, LE4(22050u), LE4(44100u), 2, 0, 16, 0, 'd', 'a', 't', 'a', LE4(n * 2)};
        fwrite(head, 1, 44, f);
        for (uint32_t i = 0; i < n; i++) {
            double t = i / 22050.0, edge = fmin(fmin(t / .005, (seconds - t) / .02), 1), a = sin(6.283185307179586 * note * t);
            int v = (int)((a + a * a * a * .4) * edge * 9000);
            fputc(v & 255, f);
            fputc((v >> 8) & 255, f);
        }
    }
    fclose(f);
    sys_sound(b, line);
}

#ifdef _WIN32
// ---------------------------------------------------------------- game: Windows
#include <mmsystem.h>

static HWND win;
static int win_key(WPARAM k) {
    if ((k >= 'A' && k <= 'Z') || (k >= '0' && k <= '9')) return key_of_letter((uint32_t)k);
    if (k >= VK_NUMPAD0 && k <= VK_NUMPAD9) return (int)(k - VK_NUMPAD0) + 26;
    switch (k) {
    case VK_LEFT: return KEY_LEFT;
    case VK_RIGHT: return KEY_RIGHT;
    case VK_UP: return KEY_UP;
    case VK_DOWN: return KEY_DOWN;
    case VK_SPACE: return KEY_SPACE;
    case VK_RETURN: return KEY_ENTER;
    case VK_ESCAPE: return KEY_ESCAPE;
    case VK_TAB: return KEY_TAB;
    case VK_BACK: return KEY_BACKSPACE;
    case VK_SHIFT: return KEY_SHIFT;
    case VK_CONTROL: return KEY_CTRL;
    }
    return -1;
}
static void win_paint(HDC dc) {
    BITMAPINFO b = {.bmiHeader = {.biSize = sizeof(BITMAPINFOHEADER), .biWidth = game.pw, .biHeight = -game.ph, .biPlanes = 1, .biBitCount = 32}};
    SetDIBitsToDevice(dc, 0, 0, (DWORD)game.pw, (DWORD)game.ph, 0, 0, 0, (UINT)game.ph, game.px, &b, DIB_RGB_COLORS);
}
static LRESULT CALLBACK win_event(HWND w, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_CLOSE: game.closed = 1; return 0;
    case WM_KEYDOWN: case WM_SYSKEYDOWN:
        game_event_key(win_key(a), 1);
        if (m == WM_KEYDOWN) return 0;
        break;
    case WM_KEYUP: case WM_SYSKEYUP:
        game_event_key(win_key(a), 0);
        if (m == WM_KEYUP) return 0;
        break;
    case WM_KILLFOCUS: memset(game.down, 0, sizeof game.down); break;
    case WM_MOUSEMOVE:
        game.mouse_x = (short)LOWORD(b);
        game.mouse_y = (short)HIWORD(b);
        return 0;
    case WM_LBUTTONDOWN: SetCapture(w), game_event_mouse(1); return 0;
    case WM_LBUTTONUP: ReleaseCapture(), game_event_mouse(0); return 0;
    case WM_PAINT: {
        PAINTSTRUCT p;
        HDC dc = BeginPaint(w, &p);
        if (game.px) win_paint(dc);
        EndPaint(w, &p);
        return 0;
    }
    }
    return DefWindowProcW(w, m, a, b);
}
static void win_message(const char *text) { MessageBoxA(NULL, text, "Error", MB_ICONERROR); }
static void sys_open(const char *title, int line) {
    DWORD list[2];
    if (GetConsoleProcessList(list, 2) == 1) { // started with a double click: only the game must be seen
        FreeConsole();
        out_tty = 0;
        show_error = win_message;
    }
    SetProcessDPIAware();
    timeBeginPeriod(1); // short waits
    WNDCLASSEXW c = {.cbSize = sizeof c, .lpfnWndProc = win_event, .hInstance = GetModuleHandleW(NULL), .hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW),
                     .hIcon = LoadIconW(NULL, (LPCWSTR)IDI_APPLICATION), .lpszClassName = L"Colibri"};
    RegisterClassExW(&c);
    DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    RECT r = {0, 0, game.w, game.h};
    AdjustWindowRectEx(&r, style, FALSE, 0);
    int w = r.right - r.left, h = r.bottom - r.top, x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2, y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
    wchar_t t[300] = L"";
    MultiByteToWideChar(CP_UTF8, 0, title, -1, t, 299);
    win = CreateWindowExW(0, L"Colibri", t, style, x < 0 ? 0 : x, y < 0 ? 0 : y, w, h, NULL, NULL, c.hInstance, NULL);
    if (!win) fail(line, "can't open a window");
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
}
static void sys_events(void) {
    MSG m;
    while (PeekMessageW(&m, NULL, 0, 0, PM_REMOVE)) DispatchMessageW(&m);
}
static void sys_show(void) {
    HDC dc = GetDC(win);
    win_paint(dc);
    ReleaseDC(win, dc);
}
static void sys_close(void) { DestroyWindow(win); }
static void sys_sound(const char *file, int line) {
    (void)line;
    wchar_t w[1000] = L"";
    MultiByteToWideChar(CP_UTF8, 0, file, -1, w, 999);
    PlaySoundW(w, NULL, SND_FILENAME | SND_ASYNC | SND_NODEFAULT);
}

#else
// ---------------------------------------------------------------- game: Mac and Linux
#include <fcntl.h>
#include <spawn.h>
#include <sys/wait.h>
extern char **environ;
static pid_t players[32]; // the programs that play the sounds
static void sys_sound(const char *file, int line) {
    (void)line;
    int free_one = -1;
    for (int i = 0; i < 32; i++) {
        if (players[i] && waitpid(players[i], NULL, WNOHANG) != 0) players[i] = 0;
        if (!players[i]) free_one = i;
    }
    if (free_one < 0) return; // enough noise
    char path[1010];
    snprintf(path, sizeof path, "%s%s", file[0] == '-' ? "./" : "", file);
    posix_spawn_file_actions_t a;
    posix_spawn_file_actions_init(&a);
    posix_spawn_file_actions_addopen(&a, 1, "/dev/null", O_WRONLY, 0);
    posix_spawn_file_actions_addopen(&a, 2, "/dev/null", O_WRONLY, 0);
#ifdef __APPLE__
    const char *const names[] = {"/usr/bin/afplay"};
#else
    const char *const names[] = {"pw-play", "paplay", "aplay"};
#endif
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        char *args[] = {(char *)names[i], path, NULL};
        if (!posix_spawnp(&players[free_one], names[i], &a, NULL, args, environ)) break;
        players[free_one] = 0;
    }
    posix_spawn_file_actions_destroy(&a);
}
#endif

#ifdef __APPLE__
// ---------------------------------------------------------------- game: Mac
// The system is asked by name while the program runs, so any computer can make the Mac program.
#include <dlfcn.h>

typedef void *Id;
typedef struct {
    double x, y;
} MacPoint;
typedef struct {
    double x, y, w, h;
} MacRect;
static Id (*mac_class)(const char *), (*mac_sel)(const char *);
static void *mac_send;
static void *(*mac_space)(void), *(*mac_provider)(void *, const void *, size_t, void *), *(*mac_picture)(size_t, size_t, size_t, size_t, size_t, void *, uint32_t, void *, const double *, bool, int);
static void (*mac_free_picture)(void *), (*mac_free_provider)(void *);
static void *(*mac_push)(void);
static void (*mac_pop)(void *);
static Id mac_app, mac_window, mac_layer, mac_colors, mac_mode;
#define CLASS(name) mac_class(name)
#define SEND(ret, to, name, types, ...) ((ret(*) types)mac_send)(to, mac_sel(name), ##__VA_ARGS__)
#define SEND0(ret, to, name) SEND(ret, to, name, (Id, Id))
#define SEND1(ret, to, name, T, v) SEND(ret, to, name, (Id, Id, T), v)

static Id mac_text(const char *s) { return SEND1(Id, CLASS("NSString"), "stringWithUTF8String:", const char *, s); }
static void sys_open(const char *title, int line) {
    void *objc = dlopen("/usr/lib/libobjc.A.dylib", RTLD_LAZY), *kit = dlopen("/System/Library/Frameworks/AppKit.framework/AppKit", RTLD_LAZY);
    void *cg = dlopen("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics", RTLD_LAZY);
    if (!objc || !kit || !cg) fail(line, "can't open a window");
#define FIND(to, lib, name) if (!(*(void **)&to = dlsym(lib, name))) fail(line, "can't open a window (%s)", name)
    FIND(mac_class, objc, "objc_getClass");
    FIND(mac_sel, objc, "sel_registerName");
    FIND(mac_send, objc, "objc_msgSend");
    FIND(mac_push, objc, "objc_autoreleasePoolPush");
    FIND(mac_pop, objc, "objc_autoreleasePoolPop");
    FIND(mac_space, cg, "CGColorSpaceCreateDeviceRGB");
    FIND(mac_provider, cg, "CGDataProviderCreateWithData");
    FIND(mac_picture, cg, "CGImageCreate");
    FIND(mac_free_picture, cg, "CGImageRelease");
    FIND(mac_free_provider, cg, "CGDataProviderRelease");
    void *pool = mac_push();
    mac_app = SEND0(Id, CLASS("NSApplication"), "sharedApplication");
    SEND1(bool, mac_app, "setActivationPolicy:", long, 0);
    MacRect r = {0, 0, game.w, game.h};
    mac_window = SEND(Id, SEND0(Id, CLASS("NSWindow"), "alloc"), "initWithContentRect:styleMask:backing:defer:", (Id, Id, MacRect, unsigned long, unsigned long, bool), r, 7ul, 2ul, false);
    if (!mac_window) fail(line, "can't open a window");
    SEND1(void, mac_window, "setReleasedWhenClosed:", bool, false);
    SEND1(void, mac_window, "setTitle:", Id, mac_text(title));
    SEND1(void, mac_window, "setAcceptsMouseMovedEvents:", bool, true);
    SEND0(void, mac_window, "center");
    if (SEND0(double, mac_window, "backingScaleFactor") >= 1.5) game.scale = 2;
    Id view = SEND0(Id, mac_window, "contentView");
    SEND1(void, view, "setWantsLayer:", bool, true);
    mac_layer = SEND0(Id, view, "layer");
    mac_colors = mac_space();
    mac_mode = SEND0(Id, mac_text("kCFRunLoopDefaultMode"), "retain");
    SEND0(void, mac_app, "finishLaunching");
    SEND1(void, mac_window, "makeKeyAndOrderFront:", Id, NULL);
    SEND1(void, mac_app, "activateIgnoringOtherApps:", bool, true);
    mac_pop(pool);
}
static int mac_key(int code, Id event) {
    switch (code) {
    case 123: return KEY_LEFT;
    case 124: return KEY_RIGHT;
    case 126: return KEY_UP;
    case 125: return KEY_DOWN;
    case 49: return KEY_SPACE;
    case 36: case 76: return KEY_ENTER;
    case 53: return KEY_ESCAPE;
    case 48: return KEY_TAB;
    case 51: return KEY_BACKSPACE;
    }
    // the letter written on the key, whatever the keyboard; the top row gives digits on every keyboard
    static const int digits[] = {29, 18, 19, 20, 21, 23, 22, 26, 28, 25};
    for (int i = 0; i < 10; i++)
        if (code == digits[i]) return 26 + i;
    Id t = SEND0(Id, event, "charactersIgnoringModifiers");
    const char *s = t ? SEND0(const char *, t, "UTF8String") : NULL;
    return s && s[0] && !s[1] ? key_of_letter((uint32_t)s[0]) : -1;
}
static void sys_events(void) {
    static int held[128]; // the letter may change while a key is down (shift...): remember it
    void *pool = mac_push();
    Id e;
    while ((e = SEND(Id, mac_app, "nextEventMatchingMask:untilDate:inMode:dequeue:", (Id, Id, unsigned long long, Id, Id, bool), ~0ull, (Id)NULL, mac_mode, true))) {
        long kind = SEND0(long, e, "type");
        if (kind == 10 || kind == 11) {
            int code = SEND0(unsigned short, e, "keyCode") & 127;
            unsigned long with = SEND0(unsigned long, e, "modifierFlags");
            if (kind == 10) {
                int k = mac_key(code, e);
                if (with & 1ul << 20) { // the command key: quit or close
                    if (k == 'q' - 'a' || k == 'w' - 'a') game.closed = 1;
                    continue;
                }
                held[code] = k + 1;
                game_event_key(k, 1);
            } else {
                game_event_key(held[code] - 1, 0);
                held[code] = 0;
            }
            continue; // else the Mac makes a noise for each key
        }
        if (kind == 12) {
            unsigned long with = SEND0(unsigned long, e, "modifierFlags");
            game_event_key(KEY_SHIFT, (with >> 17) & 1);
            game_event_key(KEY_CTRL, (with >> 18) & 1);
        }
        if ((kind >= 1 && kind <= 7) && SEND0(Id, e, "window") == mac_window) {
            MacPoint p = SEND0(MacPoint, e, "locationInWindow");
            game.mouse_x = (int)p.x;
            game.mouse_y = game.h - 1 - (int)p.y;
            if (kind == 1 && game.mouse_y >= 0 && game.mouse_y < game.h && game.mouse_x >= 0 && game.mouse_x < game.w) game_event_mouse(1);
            if (kind == 2) game_event_mouse(0);
        }
        SEND1(void, mac_app, "sendEvent:", Id, e);
    }
    if (!SEND0(bool, mac_window, "isKeyWindow")) memset(game.down, 0, sizeof game.down);
    if (!SEND0(bool, mac_window, "isVisible") && !SEND0(bool, mac_window, "isMiniaturized") && !SEND0(bool, mac_app, "isHidden")) game.closed = 1;
    mac_pop(pool);
}
static void mac_release(void *info, const void *p, size_t n) {
    (void)info, (void)n;
    free((void *)p);
}
static void sys_show(void) {
    size_t n = (size_t)game.pw * (size_t)game.ph * 4;
    void *copy = malloc(n), *pool = mac_push();
    if (!copy) out_of_memory();
    memcpy(copy, game.px, n);
    void *from = mac_provider(NULL, copy, n, (void *)mac_release);
    void *picture = mac_picture((size_t)game.pw, (size_t)game.ph, 8, 32, (size_t)game.pw * 4, mac_colors, 2u << 12 | 6u, from, NULL, false, 0); // blue first, last byte not used
    Id t = CLASS("CATransaction");
    SEND0(void, t, "begin");
    SEND1(void, t, "setDisableActions:", bool, true);
    SEND1(void, mac_layer, "setContents:", Id, picture);
    SEND0(void, t, "commit");
    mac_free_picture(picture);
    mac_free_provider(from);
    mac_pop(pool);
}
static void sys_close(void) { SEND0(void, mac_window, "close"); }

#elif !defined _WIN32
// ---------------------------------------------------------------- game: Linux
// Talks to the screen directly (the X11 way, that Wayland systems understand too), so the
// program needs no library.
#include <sys/socket.h>
#include <sys/un.h>
#include <poll.h>

static struct {
    int fd;
    uint32_t next_id, root, window, pen, close_atom;
    uint32_t *keysyms;
    int first_key, per_key, keys;
    uint8_t depth;
    size_t most; // the longest request, in bytes
} x11;

static int x_write(const void *p, size_t n) {
    for (const char *b = p; n;) {
        ssize_t w = send(x11.fd, b, n, MSG_NOSIGNAL);
        if (w < 0 && errno == EINTR) continue;
        if (w <= 0) return 0;
        b += w;
        n -= (size_t)w;
    }
    return 1;
}
static int x_read(void *p, size_t n) {
    for (char *b = p; n;) {
        ssize_t r = recv(x11.fd, b, n, 0);
        if (r < 0 && errno == EINTR) continue;
        if (r <= 0) return 0;
        b += r;
        n -= (size_t)r;
    }
    return 1;
}
static void x_event(const uint8_t *e);
// The answer to the last question; what happens meanwhile is not lost.
static uint8_t *x_answer(size_t *size) {
    for (;;) {
        uint8_t head[32];
        if (!x_read(head, 32)) return NULL;
        if (head[0] == 0) return NULL;
        if (head[0] != 1) {
            x_event(head);
            continue;
        }
        uint32_t more;
        memcpy(&more, head + 4, 4);
        *size = 32 + (size_t)more * 4;
        uint8_t *b = malloc(*size);
        if (!b) out_of_memory();
        memcpy(b, head, 32);
        if (x_read(b + 32, *size - 32)) return b;
        free(b);
        return NULL;
    }
}
static uint32_t x_atom(const char *name) {
    uint8_t b[64] = {16, 0};
    uint16_t n = (uint16_t)strlen(name), len = (uint16_t)(2 + (n + 3) / 4);
    memcpy(b + 2, &len, 2);
    memcpy(b + 4, &n, 2);
    memcpy(b + 8, name, n);
    if (!x_write(b, (size_t)len * 4)) return 0;
    size_t size;
    uint8_t *a = x_answer(&size);
    uint32_t v = 0;
    if (a) memcpy(&v, a + 8, 4);
    free(a);
    return v;
}
static void x_property(uint32_t name, uint32_t type, int bits, const void *data, uint32_t n) {
    uint32_t bytes = n * (uint32_t)bits / 8, b[6 + 128] = {0};
    if (bytes > 500) return;
    b[0] = 18 | (6 + (bytes + 3) / 4) << 16;
    b[1] = x11.window;
    b[2] = name;
    b[3] = type;
    b[4] = (uint32_t)bits;
    b[5] = n;
    memcpy(b + 6, data, bytes);
    x_write(b, (size_t)(b[0] >> 16) * 4);
}
static size_t x_cookie(int screen, char *out) { // the secret that lets the programs of this user in
    char path[600];
    const char *f = getenv("XAUTHORITY"), *home = getenv("HOME");
    if (f) snprintf(path, sizeof path, "%s", f);
    else snprintf(path, sizeof path, "%s/.Xauthority", home ? home : "");
    FILE *h = fopen(path, "rb");
    if (!h) return 0;
    char part[4][512], number[16];
    snprintf(number, sizeof number, "%d", screen);
    size_t found = 0;
    for (;;) {
        int c = fgetc(h), len[4], bad = 0;
        if (c == EOF || fgetc(h) == EOF) break;
        for (int i = 0; i < 4; i++) { // address, screen, kind, secret
            int a = fgetc(h), b = fgetc(h);
            len[i] = a << 8 | b;
            if (b == EOF || len[i] > 511 || fread(part[i], 1, (size_t)len[i], h) != (size_t)len[i]) {
                bad = 1;
                break;
            }
            part[i][len[i]] = 0;
        }
        if (bad) break;
        if ((len[1] && strcmp(part[1], number)) || strcmp(part[2], "MIT-MAGIC-COOKIE-1") || len[3] > 64) continue;
        found = (size_t)len[3];
        memcpy(out, part[3], found);
        break;
    }
    fclose(h);
    return found;
}
static int x_connect(int screen) {
    struct sockaddr_un a = {.sun_family = AF_UNIX};
    for (int hidden = 0; hidden < 2; hidden++) { // a file, or a name that starts with 0
        int n = snprintf(a.sun_path + hidden, sizeof a.sun_path - 1, "/tmp/.X11-unix/X%d", screen);
        if (hidden) a.sun_path[0] = 0;
        int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
        if (fd < 0) return -1;
        if (!connect(fd, (struct sockaddr *)&a, (socklen_t)(offsetof(struct sockaddr_un, sun_path) + (size_t)n + (size_t)(!hidden || 1)))) return fd;
        close(fd);
    }
    return -1;
}
static void sys_open(const char *title, int line) {
    const char *display = getenv("DISPLAY"), *at = display ? strchr(display, ':') : NULL;
    if (!at) fail(line, "there is no screen here to open a window (DISPLAY is not set)");
    int screen = atoi(at + 1);
    if ((x11.fd = x_connect(screen)) < 0) fail(line, "can't reach the screen \"%s\"", display);
    char secret[64];
    size_t n = x_cookie(screen, secret);
    uint8_t hello[12 + 20 + 64] = {'l', 0, 11, 0, 0, 0};
    size_t size = 12;
    if (n) {
        hello[6] = 18;
        hello[8] = (uint8_t)n;
        memcpy(hello + 12, "MIT-MAGIC-COOKIE-1", 18);
        memcpy(hello + 32, secret, n);
        size = 32 + ((n + 3) & ~(size_t)3);
    }
    uint8_t head[8];
    uint16_t words;
    if (!x_write(hello, size) || !x_read(head, 8)) fail(line, "the screen doesn't answer");
    memcpy(&words, head + 6, 2);
    uint8_t *info = calloc(1, (size_t)words * 4 + 64);
    if (!info) out_of_memory();
    if (!x_read(info, (size_t)words * 4) || head[0] != 1) fail(line, "the screen says no (%.100s)", head[0] == 0 ? (char *)info : "");
    uint32_t base, visual;
    uint16_t vendor, longest;
    memcpy(&base, info + 4, 4);
    memcpy(&vendor, info + 16, 2);
    memcpy(&longest, info + 18, 2);
    int formats = info[21];
    x11.first_key = info[26];
    x11.keys = info[27] - info[26] + 1;
    x11.most = (size_t)longest * 4;
    const uint8_t *root = info + 32 + ((vendor + 3u) & ~3u) + formats * 8;
    memcpy(&x11.root, root, 4);
    memcpy(&visual, root + 32, 4);
    x11.depth = root[38];
    uint16_t sw, sh;
    memcpy(&sw, root + 20, 2);
    memcpy(&sh, root + 22, 2);
    if (x11.depth != 24 && x11.depth != 32) fail(line, "this screen has too few colors");
    free(info);
    x11.window = base;
    x11.pen = base + 1;
    int left = (sw - game.w) / 2, top = (sh - game.h) / 2;
    uint32_t place = (uint32_t)(left > 0 ? left : 0) | (uint32_t)(top > 0 ? top : 0) << 16, room = (uint32_t)game.w | (uint32_t)game.h << 16;
    uint32_t wanted = 1 | 2 | 4 | 8 | 64 | 1u << 15 | 1u << 21; // keys, buttons, mouse, shown again, focus
    uint32_t make[] = {1 | 10 << 16 | (uint32_t)x11.depth << 8, x11.window, x11.root, place, room, 1u << 16, visual, 1 << 1 | 1 << 11, 0, wanted};
    uint32_t pen[] = {55 | 4 << 16, x11.pen, x11.window, 0}, map[] = {8 | 2 << 16, x11.window};
    x_write(make, sizeof make);
    x_write(pen, sizeof pen);
    uint32_t utf8 = x_atom("UTF8_STRING"), protocols = x_atom("WM_PROTOCOLS");
    x11.close_atom = x_atom("WM_DELETE_WINDOW");
    x_property(39, utf8, 8, title, (uint32_t)strlen(title));
    x_property(x_atom("_NET_WM_NAME"), utf8, 8, title, (uint32_t)strlen(title));
    x_property(protocols, 4, 32, &x11.close_atom, 1);
    uint32_t w = (uint32_t)game.w, h = (uint32_t)game.h, hints[18] = {1 << 4 | 1 << 5, 0, 0, 0, 0, w, h, w, h}; // the size can't change
    x_property(40, 41, 32, hints, 18);
    uint32_t ask_keys[] = {101 | 2 << 16, (uint32_t)x11.first_key | (uint32_t)x11.keys << 8};
    x_write(ask_keys, sizeof ask_keys);
    size_t got;
    uint8_t *a = x_answer(&got);
    if (!a || !a[1]) fail(line, "the screen doesn't know the keyboard");
    x11.per_key = a[1];
    x11.keysyms = malloc(got);
    if (!x11.keysyms) out_of_memory();
    memcpy(x11.keysyms, a + 32, got - 32);
    x11.keys = (int)((got - 32) / 4 / a[1]);
    free(a);
    if (!x_write(map, sizeof map)) fail(line, "can't open a window");
}
static int x_key(int code) {
    int i = code - x11.first_key;
    if (i < 0 || i >= x11.keys) return -1;
    for (int k = 0; k < x11.per_key && k < 2; k++) {
        uint32_t s = x11.keysyms[i * x11.per_key + k];
        switch (s) {
        case 0xff51: return KEY_LEFT;
        case 0xff53: return KEY_RIGHT;
        case 0xff52: return KEY_UP;
        case 0xff54: return KEY_DOWN;
        case 0x20: return KEY_SPACE;
        case 0xff0d: case 0xff8d: return KEY_ENTER;
        case 0xff1b: return KEY_ESCAPE;
        case 0xff09: return KEY_TAB;
        case 0xff08: return KEY_BACKSPACE;
        case 0xffe1: case 0xffe2: return KEY_SHIFT;
        case 0xffe3: case 0xffe4: return KEY_CTRL;
        }
        if (s < 128 && key_of_letter(s) >= 0) return key_of_letter(s); // on a French keyboard, digits come second
    }
    return -1;
}
static uint8_t x_up; // a key that went up: when it goes down again at the same time, it only repeats
static uint32_t x_up_time;
static void x_event(const uint8_t *e) {
    int kind = e[0] & 127;
    uint32_t time;
    int16_t x, y;
    memcpy(&time, e + 4, 4);
    memcpy(&x, e + 24, 2);
    memcpy(&y, e + 26, 2);
    if (x_up && !(kind == 2 && e[1] == x_up && time - x_up_time < 2)) game_event_key(x_key(x_up), 0);
    x_up = 0;
    if (kind == 2) game_event_key(x_key(e[1]), 1);
    else if (kind == 3) {
        x_up = e[1];
        x_up_time = time;
    } else if (kind >= 4 && kind <= 6) {
        game.mouse_x = x;
        game.mouse_y = y;
        if (kind < 6 && e[1] == 1) game_event_mouse(kind == 4);
    } else if (kind == 10) memset(game.down, 0, sizeof game.down);
    else if (kind == 33) {
        uint32_t what;
        memcpy(&what, e + 12, 4);
        if (what == x11.close_atom) game.closed = 1;
    }
}
static void sys_events(void) {
    for (;;) {
        struct pollfd p = {.fd = x11.fd, .events = POLLIN};
        if (poll(&p, 1, 0) <= 0) break;
        uint8_t e[32];
        if (!x_read(e, 32)) { // the screen is gone
            game.closed = 1;
            return;
        }
        if (e[0] > 1) x_event(e);
    }
    if (x_up) game_event_key(x_key(x_up), 0);
    x_up = 0;
}
static void sys_show(void) {
    size_t row = (size_t)game.pw * 4, rows = (x11.most - 24) / row;
    if (!rows) return;
    for (size_t y = 0; y < (size_t)game.ph; y += rows) { // one request can't be longer than x11.most
        size_t n = (size_t)game.ph - y < rows ? (size_t)game.ph - y : rows;
        uint32_t head[6] = {72 | 2 << 8 | (uint32_t)(6 + n * row / 4) << 16, x11.window, x11.pen, (uint32_t)game.pw | (uint32_t)n << 16, (uint32_t)y << 16, (uint32_t)x11.depth << 8};
        if (!x_write(head, 24) || !x_write(game.px + y * (size_t)game.pw, n * row)) {
            game.closed = 1;
            return;
        }
    }
}
static void sys_close(void) { close(x11.fd); }
#endif

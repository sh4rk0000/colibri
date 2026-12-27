// ---------------------------------------------------------------- game: what is the same everywhere
// This file, game_pictures.c, game_sound.c and game_paint.c never talk to the system: game_system.c
// does, with the functions `sys_...` below, and it tells what happens with the functions
// `game_event_...`. game_card.c talks to the graphics card.

enum { KEYS = 52, PADS = 4 };
static const char *const key_names[KEYS] = {
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z",
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "left", "right", "up", "down", "space", "enter", "escape", "tab", "backspace",
    "delete", "home", "end", "pageup", "pagedown", "shift", "ctrl"};
enum { KEY_LEFT = 36, KEY_RIGHT, KEY_UP, KEY_DOWN, KEY_SPACE, KEY_ENTER, KEY_ESCAPE, KEY_TAB, KEY_BACKSPACE, KEY_DELETE, KEY_HOME, KEY_END, KEY_PAGEUP, KEY_PAGEDOWN, KEY_SHIFT, KEY_CTRL };
enum { PAD_BUTTONS = 16 };
static const char *const pad_names[PAD_BUTTONS] = {"a", "b", "x", "y", "l", "r", "l2", "r2", "l3", "r3", "select", "start", "left", "right", "up", "down"};
typedef struct {
    int here;           // plugged in
    uint32_t down, hit; // one bit for each button: is it down, did it go down since the last image
    double stick[4];    // x, y, x2, y2: from -1 to 1, down is 1
} Pad;
typedef struct { // a letter, or the name of a key that edits a text, like "shift left"
    char t[24];
    uint8_t name;
} Typed;

static struct {
    int open, closed;
    int w, h;            // the size for the program
    double scale, base;  // real points for one point of the program: now, and in a window that nobody touched
    int follow;          // when the window changes, the program gets another size instead of another scale
    int win_w, win_h;    // the real size inside the window
    int new_w, new_h;    // what it becomes with the next image
    int pw, ph, px_x, px_y; // the real size of the drawing, and its place in the window
    int x0, y0, x1, y1;  // only this part can change (see game_clip)
    uint32_t *px;        // blue, green, red, nothing. Old while the graphics card draws: see draw_here
    uint8_t down[KEYS], hit[KEYS], again[KEYS], shortcut; // shortcut: the key for "copy" is down
    int mouse_x, mouse_y;
    uint8_t button[3], click[3]; // left, right, middle
    double wheel;
    int typing; // the program reads what is typed
    int writing; // a field has the focus in this image: a phone shows its keyboard
    Typed *typed;
    int typed_n, typed_max;
    Pad pads[PADS], raw[PADS]; // raw: what the system says
    int with_pads;
    int news, calm; // did something happen, and for how many images did nothing happen
    const char *play; // without a window: what the user does, and how many images are left
    int hidden, images, image;
    char *copied;
    size_t copied_n;
    double next;
} game;
// `coli watch` (src/watch.rs) starts the program again and again: each window writes its place in a
// file, and the next one opens there, without taking the keyboard.
static struct {
    const char *file;
    int again;      // there was a window before this one
    int place[4];   // x, y, width and height, as the system counts them
    int wanted[2];  // the size that the program asked for
} watched;

#ifdef __wasm__
PAGE(image) void page_image(double rest); // and not before `rest`, if nothing happens
static uint64_t asked; // the keys that the program looks at, one bit for each: a phone shows them
#endif
static void sys_open(const char *title, int line); // sets game.base, and says the size with game_event_size
static void sys_events(void);
static void sys_wait(double most); // until something happens
static void sys_show(void); // game.px, in the window
static void sys_close(void);
static void sys_full_screen(int on);
static void sys_pads(void); // fills game.raw
static void sys_copy(const char *text, size_t n);
static char *sys_paste(size_t *n);   // for free(), or NULL
static void sys_share(void (*what)(size_t band), size_t n); // calls it for 0 to n - 1, with all the cores
static int sys_sound_start(void);    // from now on, calls sound_mix from another thread. 0: no sound here
static void sys_sound_lock(int on);
static void draw_now(void);   // paints what is in the list
static void draw_here(void);  // the same, and the result is in game.px
static void draw_new(void);   // another image starts
// The graphics card: see game_card.c
typedef struct Picture Picture;
static void card_start(int calm); // calm: the window rests most of the time, and doesn't need it
static void card_next(void);  // between two images: it may be ready now
static int card_shown(void);  // shows the image. 0: there is no card, or it is gone
static void card_stop(void);
static int card_draw(void);   // draws the list. 0: there is no card, or it is gone
static void card_forget(Picture *p); // it changes
static void card_read(void);  // game.px becomes what the card has drawn

static int key_of_letter(uint32_t c) {
    if (c >= 'a' && c <= 'z') return (int)c - 'a';
    if (c >= 'A' && c <= 'Z') return (int)c - 'A';
    if (c >= '0' && c <= '9') return (int)c - '0' + 26;
    return -1;
}
static void game_type(const char *t, size_t n, int name) {
    if (!game.typing || n >= sizeof game.typed->t || game.typed_n > 100000) return;
    if (game.typed_n == game.typed_max) {
        game.typed_max = game.typed_max * 2 + 32;
        game.typed = realloc(game.typed, (size_t)game.typed_max * sizeof(Typed));
        if (!game.typed) out_of_memory();
    }
    Typed *e = &game.typed[game.typed_n++];
    memcpy(e->t, t, n);
    e->t[n] = 0;
    e->name = (uint8_t)name;
}
// Letters, as UTF-8. The systems also send signs that nobody can see, for keys like the arrows.
static void game_event_text(const char *t) {
    game.news = 1;
    while (*t) {
        const uint8_t *u = (const uint8_t *)t;
        size_t n = 1;
        while ((u[n] & 0xC0) == 0x80) n++;
        int control = u[0] < 32 || u[0] == 127 || (u[0] == 0xC2 && u[1] < 0xA0) || (u[0] == 0xEF && u[1] >= 0x9C && u[1] <= 0xA3);
        if (!control) game_type(t, n, 0);
        t += n;
    }
}
// Keys, buttons and gamepads: what goes down and up again between two images is not lost, the next
// image sees it down.
static void game_event_key(int k, int down) { // also each time that a key repeats
    game.news = 1;
    if (k < 0) return;
    if (down) {
        if (!game.down[k]) game.hit[k] = 1;
        game.again[k] = 1;
        if (k < KEY_SHIFT && k != KEY_SPACE && (k >= KEY_LEFT || game.shortcut)) {
            char b[32];
            int n = snprintf(b, sizeof b, "%s%s%s", game.shortcut ? "ctrl " : "", game.down[KEY_SHIFT] ? "shift " : "", key_names[k]);
            game_type(b, (size_t)n, 1);
        }
    }
    game.down[k] = (uint8_t)down;
}
static void game_event_button(int which, int down) { // 0: left, 1: right, 2: middle
    game.news = 1;
    if (down && !game.button[which]) game.click[which] = 1;
    game.button[which] = (uint8_t)down;
}
static void game_event_mouse(double x, double y) { // real points of the window
    game.news = 1;
    x = floor((x - game.px_x) / game.scale), y = floor((y - game.px_y) / game.scale);
    game.mouse_x = (int)fmax(-1e6, fmin(1e6, x));
    game.mouse_y = (int)fmax(-1e6, fmin(1e6, y));
}
static void game_event_wheel(double notches) { // down is more than 0
    game.news = 1;
    game.wheel += notches;
}
static void game_event_size(int w, int h) { // real points
    if (w < 1 || h < 1 || w > 16384 || h > 16384) return;
    if (w != game.new_w || h != game.new_h) game.news = 1;
    game.new_w = w;
    game.new_h = h;
}
static void game_event_away(void) { // the user looks at another window: nothing is held down any more
    memset(game.down, 0, sizeof game.down);
    memset(game.button, 0, sizeof game.button);
    game.shortcut = 0;
}

static void pad_event(Pad *p, int button, int down) {
    if (down && !(p->down >> button & 1)) p->hit |= 1u << button;
    p->down = down ? p->down | 1u << button : p->down & ~(1u << button);
}

static void game_clip(double x, double y, double w, double h, int line);
// Between two images: the drawing takes the new size of the window, and keeps what it shows.
static void game_resize(void) {
    if (game.new_w == game.win_w && game.new_h == game.win_h) return;
    if (game.px) draw_here();
    int pw = game.win_w = game.new_w, ph = game.win_h = game.new_h, old_w = game.pw, old_h = game.ph;
    if (game.follow) {
        game.scale = game.base;
        game.w = (int)fmax(1, floor(pw / game.base));
        game.h = (int)fmax(1, floor(ph / game.base));
    } else {
        game.scale = fmin(pw / (double)game.w, ph / (double)game.h);
        pw = (int)fmax(1, fmin(pw, floor(game.w * game.scale + .5)));
        ph = (int)fmax(1, fmin(ph, floor(game.h * game.scale + .5)));
    }
    game.px_x = (game.win_w - pw) / 2;
    game.px_y = (game.win_h - ph) / 2;
    uint32_t *old = game.px, *new = calloc((size_t)pw * (size_t)ph, 4);
    if (!new) out_of_memory();
    if (old)
        for (int y = 0; y < ph; y++)
            for (int x = 0; x < pw; x++) new[(size_t)y * (size_t)pw + (size_t)x] = old[(size_t)((int64_t)y * old_h / ph) * (size_t)old_w + (size_t)((int64_t)x * old_w / pw)];
    free(old);
    game.px = new;
    game.pw = game.x1 = pw;
    game.ph = game.y1 = ph;
    game.x0 = game.y0 = 0;
}

// Without a window: COLIBRI_NO_WINDOW is a number of images, or a file with this number, then what
// the user does, one thing on each line: "3 click 100 50" is a click during the image 3.
static void play_open(const char *how, int line) {
    static char text[1 << 14];
    if (how[0] < '0' || how[0] > '9') {
        FILE *f = fopen(how, "rb");
        if (!f) fail(line, "COLIBRI_NO_WINDOW is a number of images, or a file: \"%.200s\" can't be read", how);
        text[fread(text, 1, sizeof text - 1, f)] = 0;
        fclose(f);
        how = game.play = text;
    }
    game.hidden = 1;
    game.images = atoi(how);
}
static void game_play(void) {
    for (const char *s = game.play; s && (s = strchr(s, '\n'));) {
        int at = 0, used = 0, n = (int)strcspn(++s, "\r\n");
        char what[16], all[300], *rest = all;
        snprintf(all, sizeof all, "%.*s", n, s);
        if (sscanf(all, "%d %15s%n", &at, what, &used) < 2) continue;
        rest += used + (all[used] == ' ');
        int step = game.image - at; // 0, then 1 for what ends one image later
        double x = 0, y = 0, x2 = 0, y2 = 0, s = game.scale;
        if (step < 0 || step > 2) continue;
        int tap = !strcmp(what, "tap"); // down and up during the same image
        if (!strcmp(what, "key") || (tap && !strchr(rest, ' '))) {
            int shift = !strncmp(rest, "shift ", 6), ctrl = !strncmp(rest, "ctrl ", 5);
            rest += shift ? 6 : ctrl ? 5 : 0;
            for (int k = 0; k < KEYS && step < 2; k++) {
                if (strcmp(rest, key_names[k])) continue;
                if (shift) game_event_key(KEY_SHIFT, !step);
                if (ctrl) game_event_key(KEY_CTRL, !step);
                game.shortcut = (uint8_t)(ctrl && !step);
                game_event_key(k, !step);
                if (tap) game_event_key(k, 0);
            }
        } else if (!strcmp(what, "type") && !step) game_event_text(rest);
        else if (!strcmp(what, "wheel") && !step) game_event_wheel(atof(rest));
        else if (!strcmp(what, "size") && !step && sscanf(rest, "%lf %lf", &x, &y) == 2) game_event_size((int)(x * game.base), (int)(y * game.base));
        else if (!strcmp(what, "pad")) {
            char name[16] = "";
            int k = 0;
            if (sscanf(rest, "%d %15s %lf", &k, name, &x) < 2 || k < 1 || k > PADS || step) continue;
            Pad *p = &game.raw[k - 1];
            p->here = 1;
            for (int i = 0; i < PAD_BUTTONS; i++)
                if (!strcmp(name, pad_names[i])) pad_event(p, i, x > 0);
            if (!strcmp(name, "stick")) p->stick[0] = x;
        } else if (sscanf(rest, "%lf %lf %lf %lf", &x, &y, &x2, &y2) >= 2) {
            int right = !strcmp(what, "right"), drag = !strcmp(what, "drag");
            if (!right && !drag && !tap && strcmp(what, "click") && strcmp(what, "move")) continue;
            if (step == 0) game_event_mouse(game.px_x + x * s + .5, game.px_y + y * s + .5);
            if (!strcmp(what, "move")) continue;
            if (step == 0) game_event_button(right, 1);
            if (step == 0 && tap) game_event_button(0, 0);
            if (step == 1 && drag) game_event_mouse(game.px_x + x2 * s + .5, game.px_y + y2 * s + .5);
            if (step == 1 + drag) game_event_button(right, 0);
        }
    }
}

#ifdef __wasm__
static void watch_open(void) {}
static void watch_place(void) {}
#else
static int sys_place(int *place); // of the window now, 0: not known
static void watch_open(void) {
    int size[2];
    watched.file = getenv("COLIBRI_WATCH");
    FILE *f = watched.file ? fopen(watched.file, "r") : NULL;
    if (!f) return;
    int *p = watched.place;
    watched.again = fscanf(f, "%*s %d %d %d %d %d %d", &p[0], &p[1], &p[2], &p[3], &size[0], &size[1]) == 6;
    fclose(f);
    if (!watched.again || !game.follow || size[0] != game.w || size[1] != game.h) p[2] = p[3] = 0; // the program chooses the size
}
static void watch_place(void) { // after an image
    static int told;
    int now[4] = {0, 0, game.win_w, game.win_h};
    if (!watched.file || (told && game.image % 30) || (!game.hidden && !sys_place(now)) || (told && !memcmp(now, watched.place, sizeof now))) return;
#ifdef _WIN32
    int number = (int)GetCurrentProcessId();
#else
    int number = (int)getpid();
#endif
    FILE *f = fopen(watched.file, "wb");
    if (!f) return;
    told = 1;
    memcpy(watched.place, now, sizeof now);
    fprintf(f, "%d %d %d %d %d %d %d\n", number, now[0], now[1], now[2], now[3], watched.wanted[0], watched.wanted[1]);
    fclose(f);
}
#endif

static void game_need(int line) {
    if (!game.open) fail(line, "open the window first: game.open(\"My game\")");
}
static void game_open(Text *title, int64_t w, int64_t h, uint8_t follow, int line) {
    if (game.open) fail(line, "the window is already open");
    if (w < 1 || h < 1 || w > 8192 || h > 8192) fail(line, "a window can't have the size %lld x %lld", (long long)w, (long long)h);
    char t[300];
    snprintf(t, sizeof t, "%.*s", (int)(title->len > 290 ? 290 : title->len), title->data);
    game.w = (int)w;
    game.h = (int)h;
    game.follow = follow;
    game.scale = game.base = 1;
    watched.wanted[0] = game.w;
    watched.wanted[1] = game.h;
    watch_open();
    const char *hidden = getenv("COLIBRI_NO_WINDOW");
    if (hidden) {
        play_open(hidden, line);
        if (watched.place[2]) game_event_size(watched.place[2], watched.place[3]);
        else game_event_size(game.w, game.h);
    } else sys_open(t, line);
    game_resize();
    game.open = 1;
    game.next = now_seconds();
}
static void pads_read(void) {
    static uint32_t before[PADS];
    if (!game.hidden) sys_pads();
    for (int i = 0; i < PADS; i++) {
        Pad p = game.raw[i];
        if (!p.here) p = (Pad){0};
        for (int k = 0; k < 4; k++) { // a stick that nobody touches is never exactly at 0
            double v = fmax(-1, fmin(1, p.stick[k])), away = fabs(v);
            p.stick[k] = away < .15 ? 0 : copysign((away - .15) / .85, v);
        }
        for (int k = 0; k < 4; k++) // the left stick also moves like the arrows
            if ((k % 2 ? 1 : -1) * p.stick[k / 2] > .5) p.down |= 1u << (12 + k);
        p.hit |= p.down & ~before[i];
        before[i] = p.down;
        p.down |= p.hit;
        game.raw[i].hit = 0;
        game.pads[i] = p;
    }
}
static void game_shown(void) { // this image is finished
    out_flush();
    draw_now();
    SPEED_IMAGE(0); // and not after: showing it can wait for the screen
    if (!game.hidden && !game.closed && !card_shown()) sys_show();
    memset(game.hit, 0, sizeof game.hit);
    memset(game.again, 0, sizeof game.again);
    memset(game.click, 0, sizeof game.click);
    game.wheel = 0;
    game.typed_n = 0;
    game.calm = game.news ? 0 : game.calm + 1;
    game.news = 0;
    game.image++;
    if (!game.closed) watch_place();
}
static uint8_t game_next(int line) { // and here comes another one
    SPEED_IMAGE(1);
    game.writing = 0;
    if (game.with_pads) pads_read();
    game_resize();
    draw_new();
    game_clip(0, 0, game.w, game.h, line);
    return !game.closed;
}
// Shows the image. `rest`: when nothing happens, wait for that many seconds instead of 1/60.
static uint8_t game_running(double rest, int line) {
    game_need(line);
    card_start(rest > 0);
#ifdef __wasm__
    if (waking) {
        waking = 0;
        return game_next(line);
    }
    game_shown();
    if (game.hidden && game.images-- <= 0) return 0;
    if (game.hidden) game_play();
    page_image(rest > 0 && !game.news && game.calm > 1 ? fmin(rest, 3600) : 0);
    pausing = 1;
    return 0;
#endif
    game_shown();
    if (game.hidden) {
        if (game.images-- <= 0) return 0;
        game_play();
    } else {
        sys_events();
        game.next += 1.0 / 60;
        double left = game.next - now_seconds();
        if (rest > left && !game.news && game.calm > 1 && !game.closed) { // the last image already shows what the last event did
            sys_wait(fmin(rest, 3600));
            sys_events();
            game.next = now_seconds();
        } else if (left > 0) {
            wait_seconds(left);
            sys_events(); // what happened meanwhile
        } else if (left < -0.25) game.next = now_seconds(); // too slow: don't try to catch up
    }
    return game_next(line);
}
static void game_close(int line) {
    game_need(line);
    draw_here();
    card_stop();
    if (!game.hidden && !game.closed) sys_close();
    game.closed = 1;
}
static void game_full_screen(uint8_t on, int line) {
    game_need(line);
    if (!game.hidden && !game.closed) sys_full_screen(on);
}
static int64_t game_size(uint8_t wide, int line) {
    game_need(line);
    return wide ? game.w : game.h;
}

// ---------------------------------------------------------------- game: drawing
// The functions below only write in a list what there is to paint. At the end of the image, or when
// the program asks for the color of a point, the graphics card paints it (see game_card.c). Without
// a card it is done here: the image is cut in bands, that the cores share.

enum { CLEAR, PIXELS, BOX, CIRCLE, LINE, LETTER, IMAGE, TRIANGLES };
enum { FLAT, SOLID, THROUGH }; // triangles: one over the other, or with distances. We see through the last ones
enum { CORNER = 9 };           // x, y, 1 / distance, red, green, blue, opacity, and the place in the picture
typedef struct Drawn Drawn;
static void picture_check(ListI *l, int64_t w, int64_t h, int line);
typedef struct Op Op;
struct Op {
    void (*paint)(const Op *o, int y0, int y1); // by the processor: only these rows
    int kind, x0, y0, x1, y1; // the points that it can change
    uint32_t rgb;
    int a; // 0 to 255
    union {
        struct {
            double left, top, right, bottom, r;
        } rect;
        struct {
            double x, y, r;
        } circle;
        struct {
            double ax, ay, bx, by, r;
        } line;
        struct {
            Drawn *d;
            int x, y; // the top left corner
        } letter;
        struct {
            const uint32_t *px;
            int w, h;
        } pixels;
        struct {
            Picture *p;
            int from_x, from_y, w, h; // the part of the picture
            double left, top, wide, high, co, si;
            uint8_t turned, flip, smooth;
        } image;
        struct {
            Picture *p;
            size_t first, n; // corners
            int how;
        } triangles;
    };
};
static struct {
    Op *list;
    int n, max;
    float *corners;
    size_t corners_n, corners_max;
    uint32_t *pixels; // of game.picture
    size_t pixels_max;
    double points; // to paint
    int deep;       // the distances of this image: 0 none, 1 start now, 2 there are some
} ops;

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
static int cut_x(double v) { return v < game.x0 ? game.x0 : v > game.x1 ? game.x1 : (int)v; }
static int cut_y(double v) { return v < game.y0 ? game.y0 : v > game.y1 ? game.y1 : (int)v; }
INLINE int in_range(int v, int low, int high) { return v < low ? low : v > high ? high : v; }
INLINE uint32_t *game_at(int x, int y) { return &game.px[(size_t)y * (size_t)game.pw + (size_t)x]; }
static void game_clip(double x, double y, double w, double h, int line) {
    game_need(line);
    double s = game.scale;
    x = game_limit(x), y = game_limit(y), w = game_limit(w), h = game_limit(h);
    game.x0 = game.y0 = 0, game.x1 = game.pw, game.y1 = game.ph;
    int x0 = cut_x(floor(x * s + .5)), x1 = cut_x(floor((x + w) * s + .5)), y0 = cut_y(floor(y * s + .5)), y1 = cut_y(floor((y + h) * s + .5));
    game.x0 = x0, game.x1 = x1 < x0 ? x0 : x1, game.y0 = y0, game.y1 = y1 < y0 ? y0 : y1;
}

static void fill(uint32_t *row, int from, int end, uint32_t rgb, int a) {
    if (a >= 255)
        for (int i = from; i < end; i++) row[i] = rgb;
    else
        for (int i = from; i < end; i++) game_blend(&row[i], rgb, a);
}
// One more thing to paint between these points, or NULL when nobody would see it.
static Op *op_new(int kind, void (*paint)(const Op *o, int y0, int y1), int x0, int y0, int x1, int y1, Paint c) {
    if (x0 >= x1 || y0 >= y1) return NULL;
    if (ops.n == 1 << 16) draw_now(); // the program never shows its image: don't fill the memory
    if (ops.n == ops.max) {
        ops.max = ops.max * 2 + 256;
        if (!(ops.list = realloc(ops.list, (size_t)ops.max * sizeof(Op)))) out_of_memory();
    }
    Op *o = &ops.list[ops.n++];
    *o = (Op){.paint = paint, .kind = kind, .x0 = x0, .y0 = y0, .x1 = x1, .y1 = y1, .rgb = c.rgb, .a = c.a};
    ops.points += (double)(x1 - x0) * (y1 - y0);
    return o;
}
static Op *op_all(int kind, void (*paint)(const Op *o, int y0, int y1), Paint c) { // it hides all that was drawn before
    ops.n = 0;
    ops.points = 0;
    ops.corners_n = 0;
    ops.deep = 0;
    return op_new(kind, paint, 0, 0, game.pw, game.ph, c);
}

static void clear_paint(const Op *o, int y0, int y1) { fill(game.px, y0 * game.pw, y1 * game.pw, o->rgb, 255); }
static void game_clear(Text *paint, int line) {
    game_need(line);
    op_all(CLEAR, clear_paint, (Paint){game_paint(paint, line).rgb, 255});
}
static void rect_paint(const Op *o, int y0, int y1) {
    double left = o->rect.left, right = o->rect.right, r = o->rect.r;
    for (int j = y0; j < y1; j++) {
        double dy = r - fmin(j + .5 - o->rect.top, o->rect.bottom - j - .5); // more than 0: this row has two round corners
        uint32_t *row = game_at(0, j);
        int from = o->x0, end = o->x1;
        if (dy > 0) {
            for (int side = 0; side < 2; side++) {
                int a = side ? in_range((int)floor(right - r), o->x0, o->x1) : o->x0, b = side ? o->x1 : in_range((int)ceil(left + r), o->x0, o->x1);
                if (side) end = a = a > from ? a : from;
                else from = b;
                for (int i = a; i < b; i++) {
                    double dx = r - fmin(i + .5 - left, right - i - .5), k = dx > 0 ? r - sqrt(dx * dx + dy * dy) + .5 : 1;
                    if (k > 0) game_blend(&row[i], o->rgb, k >= 1 ? o->a : (int)(k * o->a));
                }
            }
        }
        fill(row, from, end, o->rgb, o->a);
    }
}
static void game_rect(double x, double y, double w, double h, Text *paint, double round, int line) {
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale;
    x = game_limit(x) * s, y = game_limit(y) * s, w = game_limit(w) * s, h = game_limit(h) * s;
    double left = floor(x + .5), right = floor(x + w + .5), top = floor(y + .5), bottom = floor(y + h + .5);
    double r = fmin(game_limit(round) * s, fmin(right - left, bottom - top) / 2);
    Op *o = op_new(BOX, rect_paint, cut_x(left), cut_y(top), cut_x(right), cut_y(bottom), c);
    if (o) o->rect.left = left, o->rect.top = top, o->rect.right = right, o->rect.bottom = bottom, o->rect.r = r;
}
static void pixels_paint(const Op *o, int y0, int y1) {
    int w = o->pixels.w, h = o->pixels.h;
    for (int y = y0, before = -1; y < y1; y++) {
        uint32_t *to = game_at(0, y);
        int row = (int)((int64_t)y * h / game.ph);
        const uint32_t *from = o->pixels.px + (size_t)row * (size_t)w;
        uint64_t step = ((uint64_t)w << 32) / (uint64_t)game.pw, at = step / 2; // the middle of each point
        if (row == before) memcpy(to, to - game.pw, (size_t)game.pw * 4);
        else
            for (int x = 0; x < game.pw; x++, at += step) to[x] = from[at >> 32];
        before = row;
    }
}
// A whole picture made by the program, stretched to the window.
static void game_pixels(ListI *l, int64_t w, int64_t h, int line) {
    game_need(line);
    picture_check(l, w, h, line);
    if (ops.pixels_max < (size_t)l->len) {
        free(ops.pixels);
        ops.pixels_max = 0;
        if (!(ops.pixels = malloc((size_t)l->len * 4))) out_of_memory();
        ops.pixels_max = (size_t)l->len;
    }
    for (int64_t i = 0; i < l->len; i++) ops.pixels[i] = (uint32_t)l->data[i] & 0xffffff;
    Op *o = op_all(PIXELS, pixels_paint, (Paint){0, 255});
    o->pixels.px = ops.pixels, o->pixels.w = (int)w, o->pixels.h = (int)h;
    KEEP(l);
}
static void circle_paint(const Op *o, int y0, int y1) {
    double x = o->circle.x, y = o->circle.y, r = o->circle.r;
    for (int j = y0; j < y1; j++) {
        double dy = j + .5 - y, away = (r + 1) * (r + 1) - dy * dy, close_to = (r - 1) * (r - 1) - dy * dy;
        if (away <= 0) continue;
        double half = sqrt(away), full = r > 1 && close_to > 0 ? sqrt(close_to) : -1;
        int x0 = in_range((int)floor(x - half), o->x0, o->x1), x1 = in_range((int)ceil(x + half), o->x0, o->x1);
        int from = full > 0 ? in_range((int)ceil(x - full), x0, x1) : x1, end = full > 0 ? in_range((int)floor(x + full), from, x1) : x1;
        uint32_t *row = game_at(0, j);
        for (int i = x0; i < x1; i++) {
            if (i == from) i = end; // the middle has no soft edge
            if (i == x1) break;
            double dx = i + .5 - x, k = r - sqrt(dx * dx + dy * dy) + .5;
            if (k > 0) game_blend(&row[i], o->rgb, k >= 1 ? o->a : (int)(k * o->a));
        }
        if (from < end) fill(row, from, end, o->rgb, o->a);
    }
}
static void game_circle(double x, double y, double r, Text *paint, int line) {
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale;
    x = game_limit(x) * s, y = game_limit(y) * s, r = game_limit(r) * s;
    if (r <= 0) return;
    Op *o = op_new(CIRCLE, circle_paint, cut_x(floor(x - r - 1)), cut_y(floor(y - r - 1)), cut_x(ceil(x + r + 1)), cut_y(ceil(y + r + 1)), c);
    if (o) o->circle.x = x, o->circle.y = y, o->circle.r = r;
}
// The distance from a point to a line that goes from a to b.
INLINE double game_far(double x, double y, double ax, double ay, double bx, double by) {
    double dx = bx - ax, dy = by - ay, l = dx * dx + dy * dy, t = l > 0 ? ((x - ax) * dx + (y - ay) * dy) / l : 0;
    t = t < 0 ? 0 : t > 1 ? 1 : t;
    dx = x - ax - t * dx;
    dy = y - ay - t * dy;
    return sqrt(dx * dx + dy * dy);
}
static void line_paint(const Op *o, int y0, int y1) {
    double ax = o->line.ax, ay = o->line.ay, bx = o->line.bx, by = o->line.by, r = o->line.r;
    for (int j = y0; j < y1; j++) {
        // the part of this row that is near the line
        double lo = fmin(ax, bx), hi = fmax(ax, bx), dy = by - ay;
        if (fabs(dy) > 1e-9) {
            double slope = (bx - ax) / dy, more = (r + 2) * sqrt(1 + slope * slope), m = ax + (j + .5 - ay) * slope;
            lo = fmax(lo, m - more);
            hi = fmin(hi, m + more);
        }
        double left = floor(lo - r - 1), right = ceil(hi + r + 1);
        int x0 = left > o->x0 ? (int)fmin(left, o->x1) : o->x0, x1 = right < o->x1 ? (int)fmax(right, x0) : o->x1;
        for (int i = x0; i < x1; i++) {
            double k = r - game_far(i + .5, j + .5, ax, ay, bx, by) + .5;
            if (k > 0) game_blend(game_at(i, j), o->rgb, k >= 1 ? o->a : (int)(k * o->a));
        }
    }
}
static void game_line(double ax, double ay, double bx, double by, Text *paint, double thick, int line) {
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale, r = game_limit(thick) * s / 2;
    ax = game_limit(ax) * s, ay = game_limit(ay) * s, bx = game_limit(bx) * s, by = game_limit(by) * s;
    if (r <= 0) return;
    Op *o = op_new(LINE, line_paint, cut_x(floor(fmin(ax, bx) - r - 1)), cut_y(floor(fmin(ay, by) - r - 1)), cut_x(ceil(fmax(ax, bx) + r + 1)), cut_y(ceil(fmax(ay, by) + r + 1)), c);
    if (o) o->line.ax = ax, o->line.ay = ay, o->line.bx = bx, o->line.by = by, o->line.r = r;
}
static Text *game_pixel(double x, double y, int line) {
    game_need(line);
    char b[16] = "#000000";
    draw_here();
    if (x >= 0 && y >= 0 && x < game.w && y < game.h)
        snprintf(b, sizeof b, "#%06x", (unsigned)(*game_at((int)((floor(x) + .5) * game.scale), (int)((floor(y) + .5) * game.scale)) & 0xffffff));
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
// Other signs: three letters of UTF-8 at most, then how to draw them.
static const struct {
    char sign[4];
    const char *draw;
} game_signs[] = {
    {"°", "@00 40 44 04"}, {"·", "07 07 08 08"}, {"•", "@15 55 59 19 =27 47 =36 38 =26 48 =46 28"}, {"×", "15 6a 1a 65"}, {"÷", "07 77 43 43 4b 4b"}, {"±", "06 66 33 39 0c 6c"},
    {"«", "=34 07 3a =74 47 7a"}, {"»", "=04 37 0a =44 77 4a"}, {"¡", "04 04 07 0g"}, {"¿", "=54 54 ~57 5a 3a 0b 0g 6g 8e"}, {"’", "~30 32 04"}, {"‘", "~00 02 34"},
    {"“", "~00 02 34 ~50 52 84"}, {"”", "~30 32 04 ~80 82 54"}, {"–", "07 77"}, {"—", "07 c7"}, {"…", "0c 0c 5c 5c ac ac"}, {"€", "~a2 80 20 26 2c 8c aa =04 64 =08 58"},
    {"£", "~82 70 20 25 2c =0c 8c =07 57"}, {"œ", "@04 74 7c 0c =78 e8 ~e8 e4 74 78 7c dc ea"}, {"Œ", "~70 00 06 0c 7c =f0 70 7c fc =76 d6"}, {"æ", "@04 64 6c 0c =64 6c =68 d8 ~d8 d4 64 68 6c cc da"},
    {"ß", "~0c 04 00 60 65 35 ~35 87 8c 4c 3c"}, {"²", "~02 00 40 43 04 07 =07 47"}, {"³", "~00 40 43 13 ~13 44 47 07"}, {"µ", "=04 0g ~04 0c 6c 78 =74 7c"},
    {"←", "=a7 07 43 =07 4b"}, {"→", "=07 a7 63 =a7 6b"}, {"↑", "=4c 42 06 =42 86"}, {"↓", "=42 4c 08 =4c 88"}, {"✓", "=07 4b b1"}, {"✕", "03 88 08 83"}, {"−", "07 77"}};
enum { SIGNS = sizeof game_signs / sizeof *game_signs, GLYPHS = 192 + SIGNS };
static const char *glyph_accent(char second) { // its place in game_accents, where all the letters start with C3
    for (const char *a = game_accents; *a; a += 4)
        if (a[1] == second) return a;
    return NULL;
}
// Reads one letter at *p: below 128 as is, then those with accents, then the signs. 127: we don't have it.
static int glyph_next(const char **p, const char *end) {
    const char *s = *p, *e = s + 1;
    while (e < end && (*e & 0xC0) == 0x80) e++;
    *p = e;
    unsigned char c = (unsigned char)*s;
    if (e - s == 1) return c < 128 && (c > 31 || c == '\t') ? c : 127;
    if (e - s == 2 && c == 0xC3 && glyph_accent(s[1])) return 128 + (s[1] & 63);
    if (e - s == 2 && c == 0xC2 && s[1] == '\xA0') return ' ';
    for (int i = 0; i < SIGNS; i++)
        if (strlen(game_signs[i].sign) == (size_t)(e - s) && !memcmp(game_signs[i].sign, s, (size_t)(e - s))) return 192 + i;
    return 127;
}
static Glyph glyph_read(int c) {
    Glyph g = {0};
    char over = 0;
    if (c == ' ' || c == '\t') {
        g.w = c == ' ' ? 4 : 20;
        return g;
    }
    if (c >= 128 && c < 192) {
        const char *a = glyph_accent((char)(0x80 | (c - 128)));
        c = (unsigned char)a[2], over = a[3];
    }
    glyph_add(&g, c >= 192 ? game_signs[c - 192].draw : c == 127 ? "=00 70 7c 0c 00" : c == 'i' && over ? "04 0c" : game_letters[c - 32], 0, 0);
    for (int i = 0; i < g.n; i++) g.w = fmaxf(g.w, fmaxf(g.s[i].ax, g.s[i].bx));
    if (over) {
        double m = g.w / 2 - 3, up = c < 'a' ? -4 : 0;
        if (over == ',') glyph_add(&g, "~3c 5d 5g 2f", m, 0);
        else glyph_add(&g, over == '\'' ? "22 40" : over == '`' ? "42 20" : over == '^' ? "=12 30 52" : over == ':' ? "11 11 51 51" : over == 'o' ? "@1/ 5/ 52 12" : "~12 2/ 43 50", m, up);
    }
    return g;
}
static double glyph_width(int c) {
    static float known[GLYPHS];
    if (known[c] == 0) known[c] = glyph_read(c).w + 1;
    return known[c] - 1;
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
        x += (glyph_width(glyph_next(&p, end)) + 3) * u;
        most = fmax(most, x - u);
    }
    return most;
}
// A letter ready to be painted. They are kept, because the same ones come back in each image.
struct Drawn {
    double u; // its size
    int c, step; // step: 0 to 3 quarters of a point to the right
    int x, y, w, h;
    uint8_t *a; // how much of each point is covered
    int card_x, card_y, card_age; // its place in the graphics card, see card_letter
};
static Drawn glyph_draw(int c, double u, int step) {
    Glyph g = glyph_read(c);
    double r = fmax(u * .85, .55), dx = step / 4.0;
    Drawn d = {.u = u, .c = c, .step = step, .x = (int)floor(-r - 1), .y = (int)floor(-6 * u - r - 1)};
    d.w = (int)ceil(dx + g.w * u + r + 1) - d.x;
    d.h = (int)ceil(16 * u + r + 1) - d.y;
    if (!(d.a = calloc((size_t)d.w * (size_t)d.h, 1))) out_of_memory();
    for (int n = 0; n < g.n; n++) {
        Seg q = {(float)(dx + g.s[n].ax * u), (float)(g.s[n].ay * u), (float)(dx + g.s[n].bx * u), (float)(g.s[n].by * u)};
        // only the points that this line of the pen can touch
        int x0 = in_range((int)floor(fminf(q.ax, q.bx) - r - 1) - d.x, 0, d.w), x1 = in_range((int)ceil(fmaxf(q.ax, q.bx) + r + 1) - d.x, 0, d.w);
        int y0 = in_range((int)floor(fminf(q.ay, q.by) - r - 1) - d.y, 0, d.h), y1 = in_range((int)ceil(fmaxf(q.ay, q.by) + r + 1) - d.y, 0, d.h);
        for (int j = y0; j < y1; j++)
            for (int i = x0; i < x1; i++) {
                double k = r - game_far(d.x + i + .5, d.y + j + .5, q.ax, q.ay, q.bx, q.by) + .5;
                uint8_t *to = &d.a[(size_t)j * (size_t)d.w + (size_t)i], v = k <= 0 ? 0 : k >= 1 ? 255 : (uint8_t)(k * 255);
                if (v > *to) *to = v;
            }
    }
    return d;
}
static void letter_paint(const Op *o, int y0, int y1) {
    const Drawn *d = o->letter.d;
    for (int j = y0; j < y1; j++) {
        const uint8_t *from = d->a + (size_t)(j - o->letter.y) * (size_t)d->w - o->letter.x;
        uint32_t *row = game_at(0, j);
        for (int i = o->x0; i < o->x1; i++)
            if (from[i]) game_blend(&row[i], o->rgb, from[i] * o->a / 255);
    }
}
static void game_text(Text *t, double x, double y, Text *paint, double size, int line) {
    enum { KEPT = 4096 };
    static Drawn kept[KEPT];
    static int count;
    static size_t bytes;
    game_need(line);
    Paint c = game_paint(paint, line);
    double s = game.scale, u = game_limit(size) * s / 17, left = x = game_limit(x) * s + u;
    y = floor(game_limit(y) * s + u * 2 + .5); // on a whole point, the letters are sharper
    if (!(u > 0)) return;
    if (u > 1000) u = 1000;
    for (const char *p = t->data, *end = p + t->len; p < end;) {
        if (*p == '\n') {
            p++;
            x = left;
            y = floor(y + u * 21 + .5);
            continue;
        }
        int g = glyph_next(&p, end);
        double w = glyph_width(g) * u, at = floor(x * 4 + .5) / 4;
        x += w + 3 * u;
        if (g == ' ' || g == '\t' || at + w + 2 * u + 2 < game.x0 || at - 2 * u - 2 > game.x1 || y + 18 * u + 2 < game.y0 || y - 8 * u - 2 > game.y1) continue;
        int step = (int)((at - floor(at)) * 4);
        uint64_t bits;
        memcpy(&bits, &u, 8);
        size_t k = (size_t)((bits ^ (uint64_t)(g * 4 + step) << 32 ^ bits >> 29) * 0x9E3779B97F4A7C15ull >> 52) % KEPT;
        while (kept[k].a && !(kept[k].u == u && kept[k].c == g && kept[k].step == step)) k = (k + 1) % KEPT;
        if (!kept[k].a) {
            if (count > KEPT / 2 || bytes > (size_t)16 << 20) { // full: start again
                draw_now();
                for (int i = 0; i < KEPT; i++) free(kept[i].a), kept[i].a = NULL;
                count = 0, bytes = 0;
            }
            kept[k] = glyph_draw(g, u, step);
            count++;
            bytes += (size_t)kept[k].w * (size_t)kept[k].h;
        }
        Drawn *d = &kept[k];
        int x0 = (int)floor(at) + d->x, y0 = (int)y + d->y;
        Op *o = op_new(LETTER, letter_paint, cut_x(x0), cut_y(y0), cut_x(x0 + d->w), cut_y(y0 + d->h), c);
        if (o) o->letter.d = d, o->letter.x = x0, o->letter.y = y0;
    }
}

// ---------------------------------------------------------------- game: keys, mouse, gamepads

static int name_find(const char *const *names, int n, Text *name) {
    for (int i = 0; i < n; i++)
        if (strlen(names[i]) == (size_t)name->len && !memcmp(names[i], name->data, (size_t)name->len)) return i;
    return -1;
}
static int short_len(Text *t) { return (int)(t->len > 40 ? 40 : t->len); }
static uint8_t game_key(Text *name, int64_t how, int line) { // 0: is it down, 1: did it go down, 2: also when it repeats
    game_need(line);
    int i = name_find(key_names, KEYS, name);
    if (i < 0) fail(line, "the key \"%.*s\" doesn't exist (try left, right, up, down, space, enter, escape, or a letter)", short_len(name), name->data);
#ifdef __wasm__
    asked |= 1ull << i;
#endif
    return how == 0 ? game.down[i] || game.hit[i] : how == 1 ? game.hit[i] : game.again[i];
}
static Text *game_typed(int line) {
    game_need(line);
    game.typing = 1;
    Text *t = &t_empty;
    for (int i = 0; i < game.typed_n; i++)
        if (!game.typed[i].name) t = t_concat(t, t_new(game.typed[i].t, strlen(game.typed[i].t)));
    return t;
}
static ListP *game_edits(int line) { // letters and names of keys, in the right order
    game_need(line);
    game.typing = 1;
    ListP *l = lP_new(game.typed_n);
    for (int i = 0; i < game.typed_n; i++) lP_add(l, t_new(game.typed[i].t, strlen(game.typed[i].t)));
    return l;
}
static void game_writing(int line) {
    game_need(line);
    game.writing = 1;
}
static void game_copy(Text *t, int line) {
    game_need(line);
    if (!game.hidden) {
        sys_copy(t->data, (size_t)t->len);
        return;
    }
    free(game.copied);
    if (!(game.copied = malloc((size_t)t->len + 1))) out_of_memory();
    memcpy(game.copied, t->data, (size_t)t->len);
    game.copied_n = (size_t)t->len;
}
static Text *game_paste(int line) {
    game_need(line);
    if (game.hidden) return t_new(game.copied, game.copied_n);
    size_t n = 0;
    char *b = sys_paste(&n);
    Text *t = b ? t_new(b, n) : &t_empty;
    free(b);
    return t;
}
static int64_t game_mouse(int64_t wide, int line) {
    game_need(line);
    return wide ? game.mouse_x : game.mouse_y;
}
static uint8_t game_button(Text *name, uint8_t now, int line) {
    static const char *const names[] = {"left", "right", "middle"};
    game_need(line);
    int i = name_find(names, 3, name);
    if (i < 0) fail(line, "the mouse has no button \"%.*s\" (there are left, right and middle)", short_len(name), name->data);
    return game.click[i] || (!now && game.button[i]);
}
static double game_wheel(int line) {
    game_need(line);
    return game.wheel;
}
static Pad *pad_get(int64_t player, int line) {
    game_need(line);
    if (player < 1 || player > PADS) fail(line, "the players of the gamepads are 1 to %d", PADS);
    if (!game.with_pads) {
        game.with_pads = 1;
        pads_read();
    }
    return &game.pads[player - 1];
}
static uint8_t game_pad(Text *name, int64_t player, uint8_t now, int line) {
    Pad *p = pad_get(player, line);
    int i = name_find(pad_names, PAD_BUTTONS, name);
    if (i < 0) fail(line, "a gamepad has no button \"%.*s\" (try left, right, up, down, a, b, x, y, l, r, start)", short_len(name), name->data);
    return ((now ? p->hit : p->down) >> i) & 1;
}
static double game_stick(Text *name, int64_t player, int line) {
    static const char *const names[] = {"x", "y", "x2", "y2"};
    Pad *p = pad_get(player, line);
    int i = name_find(names, 4, name);
    if (i < 0) fail(line, "a stick has no \"%.*s\" (there are x and y, and x2 and y2 for the right stick)", short_len(name), name->data);
    return p->stick[i];
}
static uint8_t game_has_pad(int64_t player, int line) { return pad_get(player, line)->here != 0; }
// The line of the program that is asking: this is how `ui` tells one field from another.
static int64_t game_caller(int line) {
    (void)line;
    return at_line;
}

// ---------------------------------------------------------------- game: the graphics card
// The list of game_paint.c, drawn by the graphics card. What it draws stays there, in a picture of
// the size of the window, and comes back in game.px only when somebody needs it. If there is no
// card, or if it goes away in the middle of a game, everything goes on with the processor.
//
// Each system has the same few functions, `sys_card_...`, and the same two programs for the card:
//   shape   a rectangle on the screen; for each point in it, `shape` says how much of it is covered
//   corner  triangles
// COLIBRI_CARD=0: never use the card. 1: use it even without a window (for the tests).

typedef struct {
    float box[4], p[4], q[4], s[4], c[4]; // see card_shape
} Shape;
typedef struct { // what goes to the card in one step
    int kind; // -1: shapes, else FLAT, SOLID, THROUGH: triangles
    int first, n;
    Picture *p;
} Run;
enum { LETTERS = 2048 }; // the size of the picture with all the letters
static struct {
    int ready, w, h;
    int on;    // the last image is in the card, else in game.px
    int fresh; // and game.px is the same
    int reads, tired; // how many times it came back during this image; in how many images that happened
    Shape *shapes;
    Run *runs;
    int shapes_n, shapes_max, runs_n, runs_max;
    int x, y, high; // the place of the next letter
    int age;        // becomes bigger when all the letters are forgotten
    Picture pixels; // of game.picture
} card = {.x = 1, .y = 1, .age = 1};

static void sys_card_start(int wait); // may prepare it in another thread
static int sys_card_ready(void);      // 1: it can be used, -1: never
static void *sys_card_picture(const Picture *p, int tiles); // tiles: with smaller copies, and it repeats
static void sys_card_forget(void *picture);
static int sys_card_letter(const Drawn *d); // puts it at d->card_x, d->card_y. NULL: a new empty picture
// Draws card.shapes and ops.corners in the order of card.runs. `start`: from nothing, with this color.
// `far`: 0 no distances, 1 new ones, 2 those that are there. 0: it doesn't work any more.
static int sys_card_draw(int start, uint32_t rgb, int far);
static int sys_card_read(void);  // to game.px
static int sys_card_write(void); // from game.px
static int sys_card_show(void);
static void sys_card_stop(void);

static void card_start(void) {
    const char *how = getenv("COLIBRI_CARD");
    if (how ? atoi(how) == 0 : game.hidden) return;
    sys_card_start(game.hidden);
    card.ready = sys_card_ready();
}
static void card_stop(void) {
    if (card.ready > 0) sys_card_stop();
    card.ready = -1;
    card.on = 0;
}
static void card_next(void) {
    if (!card.ready) card.ready = sys_card_ready();
    if (card.w != game.pw || card.h != game.ph) card.on = 0;
    // a program that looks at its points in every image is faster without the card
    if (card.reads && ++card.tired == 60) card_stop();
    card.reads = 0;
}
static void card_read(void) {
    if (!card.on || card.fresh) return;
    if (!sys_card_read()) card_stop();
    card.fresh = 1;
    // then a point, then a color again... each time, everybody waits: here is better until the next clear()
    if (++card.reads == 4 && !ops.far) card.on = 0;
}
static int card_shown(void) {
    if (card.ready < 1) return 0;
    if (!card.on) {
        card.w = game.pw, card.h = game.ph;
        if (sys_card_write()) card.on = card.fresh = 1;
    }
    if (card.on && sys_card_show()) return 1;
    card_read();
    card_stop();
    return 0;
}

static Run *card_run(int kind, Picture *p) {
    Run *r = card.runs_n ? &card.runs[card.runs_n - 1] : NULL;
    if (r && r->kind == kind && (r->p == p || (kind < 0 && (!r->p || !p)))) {
        if (p) r->p = p;
        return r;
    }
    if (card.runs_n == card.runs_max) {
        card.runs_max = card.runs_max * 2 + 64;
        if (!(card.runs = realloc(card.runs, (size_t)card.runs_max * sizeof(Run)))) out_of_memory();
    }
    r = &card.runs[card.runs_n++];
    *r = (Run){.kind = kind, .first = card.shapes_n, .p = p};
    return r;
}
static int card_letter(Drawn *d) { // 0: there is no room
    if (d->card_age == card.age) return 1;
    int x = card.x, y = card.y, high = card.high;
    if (x + d->w + 1 > LETTERS) x = 1, y += high + 1, high = 0;
    if (y + d->h + 1 > LETTERS) return 0;
    d->card_x = x, d->card_y = y;
    if (!sys_card_letter(d)) return 0;
    d->card_age = card.age;
    card.x = x + d->w + 1, card.y = y, card.high = d->h > high ? d->h : high;
    return 1;
}
#define FOUR(to, a, b, c, d) (to[0] = (float)(a), to[1] = (float)(b), to[2] = (float)(c), to[3] = (float)(d))
static void card_shape(const Op *o) {
    if (card.shapes_n == card.shapes_max) {
        card.shapes_max = card.shapes_max * 2 + 256;
        if (!(card.shapes = realloc(card.shapes, (size_t)card.shapes_max * sizeof(Shape)))) out_of_memory();
    }
    Picture *p = o->kind == IMAGE ? o->image.p : o->kind == PIXELS ? &card.pixels : NULL;
    card_run(-1, p)->n++;
    Shape *s = &card.shapes[card.shapes_n++];
    *s = (Shape){{0}};
    int kind = o->kind - RECT, turned = 0; // rect 0, circle 1, line 2, letter 3, image 4, pixels 5
    double mx = (o->x0 + o->x1) / 2., my = (o->y0 + o->y1) / 2.; // the middle: far from it, the numbers of a card are not exact
    FOUR(s->box, o->x0, o->y0, o->x1, o->y1);
    if (o->kind == RECT) FOUR(s->p, o->rect.left, o->rect.top, o->rect.right, o->rect.bottom), s->q[0] = (float)o->rect.r;
    else if (o->kind == CIRCLE) FOUR(s->p, o->circle.x, o->circle.y, o->circle.r, 0);
    else if (o->kind == LINE) { // its direction, where it starts and ends in this direction, and how far it is on the side
        double dx = o->line.bx - o->line.ax, dy = o->line.by - o->line.ay, l = sqrt(dx * dx + dy * dy), ax = o->line.ax - mx, ay = o->line.ay - my;
        if (l > 0) dx /= l, dy /= l;
        else dx = 1, dy = 0;
        FOUR(s->p, dx, dy, ax * dx + ay * dy, ax * dx + ay * dy + l);
        FOUR(s->q, ay * dx - ax * dy, o->line.r, (o->x1 - o->x0) / 2., (o->y1 - o->y0) / 2.);
    } else if (o->kind == LETTER) FOUR(s->p, o->letter.d->card_x - o->letter.x, o->letter.d->card_y - o->letter.y, 0, 0);
    else if (o->kind == PIXELS) {
        double kx = (double)o->pixels.w / game.pw, ky = (double)o->pixels.h / game.ph;
        kind = 5;
        FOUR(s->p, 0, 0, o->pixels.w, o->pixels.h);
        FOUR(s->q, mx * kx, kx, 0, 0);
        FOUR(s->s, (my - .5) * ky, 0, ky, 0);
    } else {
        // from a point of the screen to a point of the picture: `co` and `si` turn, then it is stretched
        double kx = o->image.w / o->image.wide, ky = o->image.h / o->image.high, co = o->image.co, si = o->image.si;
        double x = mx - o->image.left - o->image.wide / 2, y = my - o->image.top - o->image.high / 2;
        double u = o->image.w / 2. + (x * co + y * si) * kx, v = o->image.h / 2. + (y * co - x * si) * ky, back = o->image.flip ? -1 : 1;
        turned = o->image.turned;
        FOUR(s->p, o->image.from_x, o->image.from_y, o->image.w, o->image.h);
        FOUR(s->q, o->image.flip ? o->image.w - u : u, co * kx * back, si * kx * back, o->image.smooth);
        FOUR(s->s, v, -si * ky, co * ky, 0);
    }
    FOUR(s->c, o->rgb, o->a / 255., kind, turned);
}
static int card_send(int *start, uint32_t rgb) {
    int ok = sys_card_draw(*start, rgb, ops.far);
    *start = card.shapes_n = card.runs_n = 0;
    if (ops.far) ops.far = 2;
    return ok;
}
static int card_draw(void) {
    if (card.ready < 1) return 0;
    int start = ops.list[0].kind == CLEAR || ops.list[0].kind == PIXELS;
    if (!start && !card.on) return 0;
    int whole = start;
    uint32_t rgb = ops.list[0].rgb;
    for (int i = 0; i < ops.n; i++)
        if (ops.list[i].kind == LETTER && (ops.list[i].letter.d->w + 2 > LETTERS || ops.list[i].letter.d->h + 2 > LETTERS)) goto here; // an enormous one
    card.shapes_n = card.runs_n = 0;
    card.w = game.pw, card.h = game.ph;
    for (int i = 0; i < ops.n; i++) {
        const Op *o = &ops.list[i];
        if (o->kind == CLEAR) continue;
        if (o->kind == TRIANGLES) {
            Picture *p = o->triangles.p;
            if (p && !p->card[1] && !(p->card[1] = sys_card_picture(p, 1))) goto gone;
            Run *r = card_run(o->triangles.how, p);
            if (!r->n) r->first = (int)o->triangles.first;
            r->n += (int)o->triangles.n;
            continue;
        }
        Picture *p = o->kind == IMAGE ? o->image.p : NULL;
        if (o->kind == PIXELS) {
            p = &card.pixels;
            if (p->card[0]) sys_card_forget(p->card[0]);
            p->card[0] = NULL, p->px = (uint32_t *)o->pixels.px, p->w = o->pixels.w, p->h = o->pixels.h;
        }
        if (p && !p->card[0] && !(p->card[0] = sys_card_picture(p, 0))) goto gone;
        if (o->kind == LETTER && !card_letter(o->letter.d)) { // forget the old letters, once what uses them is drawn
            if (!card_send(&start, rgb) || !sys_card_letter(NULL)) goto gone;
            card.x = card.y = 1, card.high = 0, card.age++;
            if (!card_letter(o->letter.d)) goto gone;
        }
        card_shape(o);
    }
    if (!card_send(&start, rgb)) goto gone;
    card.on = 1;
    card.fresh = 0;
    return 1;
gone:
    if (!whole) card_read();
    card_stop();
here:
    if (!whole) card_read();
    card.on = 0;
    if (ops.far) ops.far = 1;
    return 0;
}

#define SHADER(...) #__VA_ARGS__
// What is the same in the three languages of the cards. `place`: the corner of a shape, where k is
// (0, 0), (1, 0), (0, 1) or (1, 1); for a line, it is a thin rectangle that leans. `shape`: the color
// of a shape at the middle of a point. `nothing`: there is a hole in the picture `t` at this point.
#define COMMON_PLACE SHADER( \
    V3 rgb(float c) { \
        float r = floor(c / 65536.0); \
        float g = floor((c - r * 65536.0) / 256.0); \
        return V3(r, g, c - r * 65536.0 - g * 256.0) / 255.0; \
    } \
    V2 place(V2 k, V4 box, V4 p, V4 q, float kind) { \
        if (kind != 2.0) return mix(box.xy, box.zw, k); \
        float r = q.y + 1.0; \
        float most = length(q.zw); \
        float along = mix(max(p.z - r, 0.0 - most), min(p.w + r, most), k.x); \
        float side = q.x + mix(0.0 - r, r, k.y); \
        return (box.xy + box.zw) * 0.5 + p.xy * along + V2(0.0 - p.y, p.x) * side; \
    })
#define COMMON_SHAPE SHADER( \
    V4 shape(V2 at, V2 middle, V4 p, V4 q, V4 s, V4 c, V2 kind PICTURES) { \
        V2 d = at - middle; \
        float cover = 1.0; \
        if (kind.x > 3.5) { \
            V2 t = V2(q.x + dot(d, q.yz), s.x + dot(d, s.yz)); \
            if (kind.y > 0.5) { \
                V2 e = min(t, p.zw - t) / V2(length(q.yz), length(s.yz)); \
                cover = clamp(min(e.x, e.y) + 0.5, 0.0, 1.0); \
            } \
            if (q.w > 0.5) t = clamp(t, V2(0.5, 0.5), p.zw - 0.5); \
            else t = clamp(floor(t + 0.001), V2(0.0, 0.0), p.zw - 1.0) + 0.5; \
            V4 color = PICTURE((p.xy + t) / PICTURE_SIZE); \
            return kind.x > 4.5 ? V4(color.rgb, 1.0) : color * cover; \
        } \
        if (kind.x > 2.5) cover = LETTER(at + p.xy); \
        else if (kind.x > 1.5) { \
            float along = dot(d, p.xy); \
            float side = d.y * p.x - d.x * p.y - q.x; \
            cover = q.y - length(V2(max(max(p.z - along, along - p.w), 0.0), side)) + 0.5; \
            if (abs(d.x) > q.z || abs(d.y) > q.w) cover = 0.0; \
        } else if (kind.x > 0.5) cover = p.z - length(at - p.xy) + 0.5; \
        else { \
            V2 e = q.x - min(at - p.xy, p.zw - at); \
            if (min(e.x, e.y) > 0.0) cover = q.x - length(e) + 0.5; \
        } \
        cover = clamp(cover, 0.0, 1.0) * c.a; \
        return V4(c.rgb * cover, cover); \
    })
#define COMMON_CORNER SHADER( \
    bool nothing(float a, float t) { return a > 1.5 ? t < 0.5 : a > -0.001 && a * t < 0.002; } \
    V4 corner(V4 c, V4 t) { \
        float a = min(abs(c.a), 1.0); \
        return V4(min(max(c.rgb, V3(0.0, 0.0, 0.0)) * t.rgb, V3(t.a, t.a, t.a)) * a, c.a < 0.0 ? 0.0 : t.a * a); \
    })

#ifdef __APPLE__
// ---------------------------------------------------------------- game: the graphics card of a Mac (Metal)

static const char mac_shader[] =
    "#include <metal_stdlib>\nusing namespace metal;\n#define V2 float2\n#define V3 float3\n#define V4 float4\n"
    "#define PICTURES , texture2d<float> pic, texture2d<float> letters, sampler near_by\n"
    "#define PICTURE(at) pic.sample(near_by, at, level(0))\n#define PICTURE_SIZE V2(pic.get_width(), pic.get_height())\n"
    "#define LETTER(at) letters.read(uint2(at)).r\n"
    COMMON_PLACE COMMON_SHAPE COMMON_CORNER SHADER(
    struct Shape { V4 box, p, q, s, c; };
    struct ShapeOut {
        V4 at [[position]];
        V2 middle [[flat]];
        V4 p [[flat]];
        V4 q [[flat]];
        V4 s [[flat]];
        V4 c [[flat]];
        V2 kind [[flat]];
    };
    vertex ShapeOut shape_in(uint v [[vertex_id]], uint i [[instance_id]], const device Shape *all [[buffer(0)]], constant V2 &size [[buffer(1)]]) {
        Shape s = all[i];
        V2 at = place(V2(v % 2, v / 2), s.box, s.p, s.q, s.c.z) / size;
        return { V4(at.x * 2 - 1, 1 - at.y * 2, 0, 1), (s.box.xy + s.box.zw) / 2, s.p, s.q, s.s, V4(rgb(s.c.x), s.c.y), s.c.zw };
    }
    fragment V4 shape_out(ShapeOut i [[stage_in]], texture2d<float> pic [[texture(0)]], texture2d<float> letters [[texture(1)]], sampler near_by [[sampler(0)]]) {
        return shape(i.at.xy, i.middle, i.p, i.q, i.s, i.c, i.kind, pic, letters, near_by);
    }
    struct Corner { packed_float3 at; packed_float4 c; packed_float2 uv; };
    struct CornerOut {
        V4 at [[position]];
        V4 c;
        V2 uv;
    };
    vertex CornerOut corner_in(uint v [[vertex_id]], const device Corner *all [[buffer(0)]], constant V2 &size [[buffer(1)]]) {
        Corner c = all[v];
        float w = 1 / c.at.z;
        return { V4(c.at.x / size.x * 2 - 1, 1 - c.at.y / size.y * 2, 0, 1) * w + V4(0, 0, 0.0005, 0), V4(c.c), V2(c.uv) };
    }
    fragment V4 corner_out(CornerOut i [[stage_in]], texture2d<float> pic [[texture(0)]], sampler tiles [[sampler(1)]]) {
        V4 t = pic.sample(tiles, i.uv);
        if (nothing(i.c.a, t.a)) discard_fragment();
        return corner(i.c, t);
    }
);
typedef struct {
    unsigned long x, y, z;
} Mac3;
static struct {
    int state; // 1: ready, -1: this Mac can't
    Id device, queue, pipes[2][2], fars[3], samplers[2]; // pipes: for shapes or triangles, without and with distances
    Id target, far, letters, white, layer, last; // last: what the card is doing
    int w, h;
} metal;
static Id mac_new(const char *name) { return SEND0(Id, CLASS(name), "new"); }
static void mac_free(Id *a) {
    if (*a) SEND0(void, *a, "release");
    *a = NULL;
}
static Id metal_texture(unsigned long format, int w, int h, int tiles, int use) { // use: 1 the shaders read it, 5 the card draws in it
    Id d = SEND(Id, CLASS("MTLTextureDescriptor"), "texture2DDescriptorWithPixelFormat:width:height:mipmapped:", (Id, Id, unsigned long, unsigned long, unsigned long, bool), format, (unsigned long)w, (unsigned long)h, tiles != 0);
    SEND1(void, d, "setUsage:", unsigned long, (unsigned long)use);
    if (use > 1) SEND1(void, d, "setStorageMode:", unsigned long, 2); // only the card sees it
    return SEND1(Id, metal.device, "newTextureWithDescriptor:", Id, d);
}
static void metal_fill(Id t, int x, int y, int w, int h, const void *px, int row) {
    struct {
        Mac3 at, size;
    } where = {{(unsigned long)x, (unsigned long)y, 0}, {(unsigned long)w, (unsigned long)h, 1}};
    SEND(void, t, "replaceRegion:mipmapLevel:withBytes:bytesPerRow:", (Id, Id, __typeof__(where), unsigned long, const void *, unsigned long), where, 0ul, px, (unsigned long)row);
}
static int metal_make(void) {
    void *lib = dlopen("/System/Library/Frameworks/Metal.framework/Metal", RTLD_LAZY);
    Id (*first)(void) = lib ? (Id(*)(void))dlsym(lib, "MTLCreateSystemDefaultDevice") : NULL;
    if (!first || !(metal.device = first()) || !(metal.queue = SEND0(Id, metal.device, "newCommandQueue"))) return 0;
    Id bad = NULL, code = SEND(Id, metal.device, "newLibraryWithSource:options:error:", (Id, Id, Id, Id, Id *), mac_text(mac_shader), (Id)NULL, &bad);
    if (!code) return 0;
    for (int k = 0; k < 4; k++) {
        Id d = mac_new("MTLRenderPipelineDescriptor"), to = SEND1(Id, SEND0(Id, d, "colorAttachments"), "objectAtIndexedSubscript:", unsigned long, 0);
        Id in = SEND1(Id, code, "newFunctionWithName:", Id, mac_text(k / 2 ? "corner_in" : "shape_in")), out = SEND1(Id, code, "newFunctionWithName:", Id, mac_text(k / 2 ? "corner_out" : "shape_out"));
        SEND1(void, d, "setVertexFunction:", Id, in);
        SEND1(void, d, "setFragmentFunction:", Id, out);
        SEND1(void, to, "setPixelFormat:", unsigned long, 80); // blue, green, red, opacity
        SEND1(void, to, "setBlendingEnabled:", bool, true);
        static const char *const names[4] = {"setSourceRGBBlendFactor:", "setSourceAlphaBlendFactor:", "setDestinationRGBBlendFactor:", "setDestinationAlphaBlendFactor:"};
        for (int i = 0; i < 4; i++) SEND1(void, to, names[i], unsigned long, i < 2 ? 1 : 5); // new + old * (1 - opacity)
        if (k % 2) SEND1(void, d, "setDepthAttachmentPixelFormat:", unsigned long, 252);
        metal.pipes[k / 2][k % 2] = SEND(Id, metal.device, "newRenderPipelineStateWithDescriptor:error:", (Id, Id, Id, Id *), d, &bad);
        mac_free(&d), mac_free(&in), mac_free(&out);
        if (!metal.pipes[k / 2][k % 2]) return 0;
    }
    mac_free(&code);
    for (int how = FLAT; how <= THROUGH; how++) {
        Id d = mac_new("MTLDepthStencilDescriptor");
        SEND1(void, d, "setDepthCompareFunction:", unsigned long, how == FLAT ? 7 : 4); // always, or if it is closer
        SEND1(void, d, "setDepthWriteEnabled:", bool, how == SOLID);
        metal.fars[how] = SEND1(Id, metal.device, "newDepthStencilStateWithDescriptor:", Id, d);
        mac_free(&d);
    }
    for (int k = 0; k < 2; k++) {
        Id d = mac_new("MTLSamplerDescriptor");
        static const char *const names[5] = {"setMinFilter:", "setMagFilter:", "setMipFilter:", "setSAddressMode:", "setTAddressMode:"};
        for (int i = 0; i < 5; i++) SEND1(void, d, names[i], unsigned long, i < 2 ? 1 : k * 2);
        metal.samplers[k] = SEND1(Id, metal.device, "newSamplerStateWithDescriptor:", Id, d);
        mac_free(&d);
    }
    uint32_t dot = 0xffffffff;
    if (!(metal.white = metal_texture(80, 1, 1, 0, 1)) || !sys_card_letter(NULL)) return 0;
    metal_fill(metal.white, 0, 0, 1, 1, &dot, 4);
    return 1;
}
static void *metal_start(void *arg) { // the system takes a moment to prepare the shaders: the game starts without waiting
    void *pool = mac_push();
    int state = metal_make() ? 1 : -1;
    mac_pop(pool);
    __atomic_store_n(&metal.state, state, __ATOMIC_RELEASE);
    return arg;
}
static void sys_card_start(int wait) {
    pthread_t t;
    if (!mac_start() || (!wait && pthread_create(&t, NULL, metal_start, NULL))) metal.state = -1;
    else if (wait) metal_start(NULL);
    else pthread_detach(t);
}
static int sys_card_ready(void) { return __atomic_load_n(&metal.state, __ATOMIC_ACQUIRE); }
static void *sys_card_picture(const Picture *p, int tiles) {
    void *pool = mac_push();
    Id t = p->w > 16384 || p->h > 16384 ? NULL : metal_texture(80, p->w, p->h, tiles, 1);
    if (t) metal_fill(t, 0, 0, p->w, p->h, p->px, p->w * 4);
    if (t && tiles && (p->w > 1 || p->h > 1)) {
        Id todo = SEND0(Id, metal.queue, "commandBuffer"), copy = SEND0(Id, todo, "blitCommandEncoder");
        SEND1(void, copy, "generateMipmapsForTexture:", Id, t);
        SEND0(void, copy, "endEncoding");
        SEND0(void, todo, "commit");
    }
    mac_pop(pool);
    return t;
}
static void sys_card_forget(void *picture) { mac_free(&picture); }
static int sys_card_letter(const Drawn *d) {
    if (d) {
        metal_fill(metal.letters, d->card_x, d->card_y, d->w, d->h, d->a, d->w);
        return 1;
    }
    void *pool = mac_push();
    mac_free(&metal.letters); // the card keeps it until what uses it is drawn
    metal.letters = metal_texture(10, LETTERS, LETTERS, 0, 1);
    mac_pop(pool);
    return metal.letters != NULL;
}
static int metal_ready(void) { // is the last work of the card all right? And is there a picture to draw in?
    if (metal.last && game.hidden) SEND0(void, metal.last, "waitUntilCompleted"); // without a window, nothing else slows us down
    if (metal.last && SEND0(unsigned long, metal.last, "status") == 5) return 0;
    if (metal.target && metal.w == card.w && metal.h == card.h) return 1;
    mac_free(&metal.target);
    mac_free(&metal.far);
    metal.w = card.w, metal.h = card.h;
    return metal.w <= 16384 && metal.h <= 16384 && (metal.target = metal_texture(80, metal.w, metal.h, 0, 5)) != NULL;
}
static void metal_go(Id todo) {
    mac_free(&metal.last);
    metal.last = SEND0(Id, todo, "retain");
    SEND0(void, todo, "commit");
}
static Id metal_buffer(const void *data, size_t n) { // the card reads it later
    return SEND0(Id, SEND(Id, metal.device, "newBufferWithBytes:length:options:", (Id, Id, const void *, unsigned long, unsigned long), data, (unsigned long)n, 0ul), "autorelease");
}
static int sys_card_draw(int start, uint32_t rgb, int far) {
    void *pool = mac_push();
    int ok = metal_ready();
    if (ok && far && !metal.far) ok = (metal.far = metal_texture(252, metal.w, metal.h, 0, 5)) != NULL;
    if (ok) {
        Id todo = SEND0(Id, metal.queue, "commandBuffer"), plan = SEND0(Id, CLASS("MTLRenderPassDescriptor"), "renderPassDescriptor");
        Id to = SEND1(Id, SEND0(Id, plan, "colorAttachments"), "objectAtIndexedSubscript:", unsigned long, 0);
        struct {
            double r, g, b, a;
        } color = {(rgb >> 16) / 255., (rgb >> 8 & 255) / 255., (rgb & 255) / 255., 1};
        SEND1(void, to, "setTexture:", Id, metal.target);
        SEND1(void, to, "setLoadAction:", unsigned long, start ? 2 : 1);
        SEND1(void, to, "setStoreAction:", unsigned long, 1);
        SEND1(void, to, "setClearColor:", __typeof__(color), color);
        if (far) {
            to = SEND0(Id, plan, "depthAttachment");
            SEND1(void, to, "setTexture:", Id, metal.far);
            SEND1(void, to, "setLoadAction:", unsigned long, far == 1 ? 2 : 1);
            SEND1(void, to, "setStoreAction:", unsigned long, 1);
            SEND1(void, to, "setClearDepth:", double, 0);
        }
        Id pen = SEND1(Id, todo, "renderCommandEncoderWithDescriptor:", Id, plan), buffers[2] = {NULL, NULL};
        float size[2] = {(float)metal.w, (float)metal.h};
        SEND(void, pen, "setVertexBytes:length:atIndex:", (Id, Id, const void *, unsigned long, unsigned long), size, sizeof size, 1ul);
        SEND(void, pen, "setFragmentTexture:atIndex:", (Id, Id, Id, unsigned long), metal.letters, 1ul);
        for (int k = 0; k < 2; k++) SEND(void, pen, "setFragmentSamplerState:atIndex:", (Id, Id, Id, unsigned long), metal.samplers[k], (unsigned long)k);
        if (card.shapes_n) buffers[0] = metal_buffer(card.shapes, (size_t)card.shapes_n * sizeof(Shape));
        if (ops.corners_n) buffers[1] = metal_buffer(ops.corners, ops.corners_n * sizeof(float));
        for (int i = 0, before = -2; i < card.runs_n; i++) {
            Run r = card.runs[i];
            int triangles = r.kind >= 0;
            if (r.kind != before) {
                SEND1(void, pen, "setRenderPipelineState:", Id, metal.pipes[triangles][far > 0]);
                if (far) SEND1(void, pen, "setDepthStencilState:", Id, metal.fars[triangles ? r.kind : FLAT]);
                SEND(void, pen, "setVertexBuffer:offset:atIndex:", (Id, Id, Id, unsigned long, unsigned long), buffers[triangles], 0ul, 0ul);
            }
            before = r.kind;
            SEND(void, pen, "setFragmentTexture:atIndex:", (Id, Id, Id, unsigned long), r.p ? r.p->card[triangles] : metal.white, 0ul);
            if (triangles) SEND(void, pen, "drawPrimitives:vertexStart:vertexCount:", (Id, Id, unsigned long, unsigned long, unsigned long), 3ul, (unsigned long)r.first, (unsigned long)r.n);
            else SEND(void, pen, "drawPrimitives:vertexStart:vertexCount:instanceCount:baseInstance:", (Id, Id, unsigned long, unsigned long, unsigned long, unsigned long, unsigned long), 4ul, 0ul, 4ul, (unsigned long)r.n, (unsigned long)r.first);
        }
        SEND0(void, pen, "endEncoding");
        metal_go(todo);
    }
    mac_pop(pool);
    return ok;
}
static int sys_card_read(void) {
    void *pool = mac_push();
    size_t row = (size_t)metal.w * 4, all = row * (size_t)metal.h;
    Mac3 zero = {0, 0, 0}, size = {(unsigned long)metal.w, (unsigned long)metal.h, 1};
    Id b = SEND(Id, metal.device, "newBufferWithLength:options:", (Id, Id, unsigned long, unsigned long), (unsigned long)all, 0ul);
    Id todo = SEND0(Id, metal.queue, "commandBuffer"), copy = SEND0(Id, todo, "blitCommandEncoder");
    if (b) SEND(void, copy, "copyFromTexture:sourceSlice:sourceLevel:sourceOrigin:sourceSize:toBuffer:destinationOffset:destinationBytesPerRow:destinationBytesPerImage:",
                (Id, Id, Id, unsigned long, unsigned long, Mac3, Mac3, Id, unsigned long, unsigned long, unsigned long), metal.target, 0ul, 0ul, zero, size, b, 0ul, (unsigned long)row, (unsigned long)all);
    SEND0(void, copy, "endEncoding");
    metal_go(todo);
    SEND0(void, todo, "waitUntilCompleted");
    int ok = b && SEND0(unsigned long, todo, "status") == 4;
    if (ok) memcpy(game.px, SEND0(void *, b, "contents"), all);
    mac_free(&b);
    mac_pop(pool);
    return ok;
}
static int sys_card_write(void) {
    void *pool = mac_push();
    int ok = metal_ready();
    if (ok) {
        size_t row = (size_t)metal.w * 4, all = row * (size_t)metal.h;
        Mac3 zero = {0, 0, 0}, size = {(unsigned long)metal.w, (unsigned long)metal.h, 1};
        Id todo = SEND0(Id, metal.queue, "commandBuffer"), copy = SEND0(Id, todo, "blitCommandEncoder");
        SEND(void, copy, "copyFromBuffer:sourceOffset:sourceBytesPerRow:sourceBytesPerImage:sourceSize:toTexture:destinationSlice:destinationLevel:destinationOrigin:",
             (Id, Id, Id, unsigned long, unsigned long, unsigned long, Mac3, Id, unsigned long, unsigned long, Mac3), metal_buffer(game.px, all), 0ul, (unsigned long)row, (unsigned long)all, size, metal.target, 0ul, 0ul, zero);
        SEND0(void, copy, "endEncoding");
        metal_go(todo);
    }
    mac_pop(pool);
    return ok;
}
static int sys_card_show(void) {
    if (!(SEND0(unsigned long, mac_window, "occlusionState") & 2)) return 1; // nobody sees the window, and it would wait
    void *pool = mac_push();
    int new = !metal.layer;
    if (new) {
        dlopen("/System/Library/Frameworks/QuartzCore.framework/QuartzCore", RTLD_LAZY);
        metal.layer = mac_new("CAMetalLayer");
        SEND1(void, metal.layer, "setDevice:", Id, metal.device);
        SEND1(void, metal.layer, "setPixelFormat:", unsigned long, 80);
        SEND1(void, metal.layer, "setFramebufferOnly:", bool, false);
        SEND1(void, metal.layer, "setColorspace:", void *, mac_colors);
        SEND1(void, metal.layer, "setAutoresizingMask:", unsigned, 18); // as big as the window
        SEND1(void, metal.layer, "setContentsGravity:", Id, mac_text(game.follow ? "resize" : "resizeAspect"));
    }
    SEND1(void, metal.layer, "setDrawableSize:", MacPoint, ((MacPoint){metal.w, metal.h}));
    Id to = SEND0(Id, metal.layer, "nextDrawable");
    if (to) {
        Id todo = SEND0(Id, metal.queue, "commandBuffer"), copy = SEND0(Id, todo, "blitCommandEncoder"), screen = SEND0(Id, to, "texture");
        SEND(void, copy, "copyFromTexture:toTexture:", (Id, Id, Id, Id), metal.target, screen);
        SEND0(void, copy, "endEncoding");
        if (new) { // the first image and its layer come at the same time
            Id t = CLASS("CATransaction");
            SEND0(void, t, "begin");
            SEND1(void, t, "setDisableActions:", bool, true);
            SEND1(void, metal.layer, "setPresentsWithTransaction:", bool, true);
            SEND1(void, metal.layer, "setFrame:", MacRect, mac_rect(mac_layer, "bounds"));
            SEND(void, mac_layer, "insertSublayer:atIndex:", (Id, Id, Id, unsigned), metal.layer, 0u);
            metal_go(todo);
            SEND0(void, todo, "waitUntilScheduled");
            SEND0(void, to, "present");
            SEND0(void, t, "commit");
            SEND1(void, metal.layer, "setPresentsWithTransaction:", bool, false);
        } else {
            SEND(void, todo, "presentDrawable:afterMinimumDuration:", (Id, Id, Id, double), to, .015);
            metal_go(todo);
        }
    }
    mac_pop(pool);
    return 1;
}
static void sys_card_stop(void) {
    void *pool = mac_push();
    if (metal.layer) SEND0(void, metal.layer, "removeFromSuperlayer");
    Id *all[] = {&metal.layer, &metal.target, &metal.far, &metal.letters, &metal.last};
    for (int i = 0; i < 5; i++) mac_free(all[i]);
    mac_pop(pool);
}

#elif defined __wasm__
// ---------------------------------------------------------------- game: the graphics card of a page (WebGL 2)
// The other half is in runtime/card.js. In the card, blue is first, like in game.px. Six shaders,
// with a 0 between them; in the picture where they draw, the first row is the one at the top.

#define PARTS "#version 300 es\nprecision highp float; precision highp int; precision highp sampler2D;\n#define V2 vec2\n#define V3 vec3\n#define V4 vec4\n"
static const char page_shader[] =
    PARTS "layout(location=0) in V4 box; layout(location=1) in V4 p; layout(location=2) in V4 q; layout(location=3) in V4 s; layout(location=4) in V4 c;"
    "uniform V2 size; flat out V2 middle; flat out V4 op, oq, os, oc; flat out V2 kind;"
    COMMON_PLACE SHADER(
    void main() {
        V2 at = place(V2(gl_VertexID % 2, gl_VertexID / 2), box, p, q, c.z);
        gl_Position = V4(at / size * 2.0 - 1.0, 0.0, 1.0);
        middle = (box.xy + box.zw) * 0.5;
        op = p; oq = q; os = s; oc = V4(rgb(c.x).bgr, c.y); kind = c.zw;
    }) "\0"
    PARTS "#define PICTURES\n#define PICTURE(at) textureLod(pic, at, 0.0)\n#define PICTURE_SIZE V2(textureSize(pic, 0))\n#define LETTER(at) texelFetch(letters, ivec2(at), 0).r\n"
    "uniform sampler2D pic, letters; flat in V2 middle; flat in V4 op, oq, os, oc; flat in V2 kind; out V4 color;"
    COMMON_SHAPE SHADER(void main() { color = shape(gl_FragCoord.xy, middle, op, oq, os, oc, kind); }) "\0"
    PARTS SHADER(
    layout(location=0) in V3 at; layout(location=1) in V4 c; layout(location=2) in V2 uv;
    uniform V2 size; out V4 oc; out V2 ouv;
    void main() {
        gl_Position = V4(at.xy / size * 2.0 - 1.0, 0.0, 1.0) / at.z;
        oc = c.bgra; ouv = uv;
    }) "\0"
    PARTS "uniform sampler2D pic; in V4 oc; in V2 ouv; out V4 color;"
    COMMON_CORNER SHADER(
    void main() { // the distance goes from 1 / 0.0005 to 0, that is where a decimal number is the most exact
        V4 t = texture(pic, ouv);
        if (nothing(oc.a, t.a)) discard;
        color = corner(oc, t);
        gl_FragDepth = gl_FragCoord.w * 0.0005;
    }) "\0"
    PARTS SHADER(void main() { gl_Position = V4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0); }) "\0"
    PARTS SHADER(
    uniform sampler2D pic; out V4 color;
    void main() {
        ivec2 at = ivec2(gl_FragCoord.xy);
        color = V4(texelFetch(pic, ivec2(at.x, textureSize(pic, 0).y - 1 - at.y), 0).bgr, 1.0);
    });

PAGE(card_start) int page_card_start(const char *shaders, size_t n);
PAGE(card_picture) int page_card_picture(const uint32_t *px, int w, int h, int tiles); // gives its number, or 0
PAGE(card_forget) void page_card_forget(int picture);
PAGE(card_letter) void page_card_letter(const uint8_t *a, int x, int y, int w, int h);
PAGE(card_begin) int page_card_begin(int w, int h, int start, double r, double g, double b, int far, const Shape *shapes, int numbers, const float *corners, int more);
PAGE(card_run) void page_card_run(int kind, int first, int n, int picture);
PAGE(card_read) int page_card_read(uint32_t *px, int w, int h);
PAGE(card_write) int page_card_write(const uint32_t *px, int w, int h);
PAGE(card_show) int page_card_show(void);
static int page_card;
static void sys_card_start(int wait) {
    (void)wait;
    page_card = page_card_start(page_shader, sizeof page_shader - 1) ? 1 : -1;
    if (page_card > 0) sys_card_letter(NULL);
}
static int sys_card_ready(void) { return page_card; }
static void *sys_card_picture(const Picture *p, int tiles) { return (void *)(uintptr_t)page_card_picture(p->px, p->w, p->h, tiles); }
static void sys_card_forget(void *picture) { page_card_forget((int)(uintptr_t)picture); }
static int sys_card_letter(const Drawn *d) {
    if (d) page_card_letter(d->a, d->card_x, d->card_y, d->w, d->h);
    else page_card_letter(NULL, 0, 0, LETTERS, LETTERS);
    return 1;
}
static int sys_card_draw(int start, uint32_t rgb, int far) {
    if (!page_card_begin(card.w, card.h, start, (rgb >> 16) / 255., (rgb >> 8 & 255) / 255., (rgb & 255) / 255., far, card.shapes, card.shapes_n * (int)(sizeof(Shape) / sizeof(float)), ops.corners, (int)ops.corners_n)) return 0;
    for (int i = 0; i < card.runs_n; i++) page_card_run(card.runs[i].kind, card.runs[i].first, card.runs[i].n, card.runs[i].p ? (int)(uintptr_t)card.runs[i].p->card[card.runs[i].kind >= 0] : 0);
    return 1;
}
static int sys_card_read(void) { return page_card_read(game.px, card.w, card.h); }
static int sys_card_write(void) { return page_card_write(game.px, card.w, card.h); }
static int sys_card_show(void) { return page_card_show(); }
static void sys_card_stop(void) {}

#else
static void sys_card_start(int wait) { (void)wait; }
static int sys_card_ready(void) { return -1; }
static void *sys_card_picture(const Picture *p, int tiles) { return (void)p, (void)tiles, NULL; }
static void sys_card_forget(void *picture) { (void)picture; }
static int sys_card_letter(const Drawn *d) { return (void)d, 0; }
static int sys_card_draw(int start, uint32_t rgb, int far) { return (void)start, (void)rgb, (void)far, 0; }
static int sys_card_read(void) { return 0; }
static int sys_card_write(void) { return 0; }
static int sys_card_show(void) { return 0; }
static void sys_card_stop(void) {}
#endif

// ---------------------------------------------------------------- game: triangles
// `corners` has 9 numbers for each corner: x, y, distance, red, green, blue, opacity, u, v.

static void game_triangles(ListF *l, Text *file, uint8_t light, int line) {
    game_need(line);
    if (l->len % (3 * CORNER)) fail(line, "a triangle is made of %d numbers, 9 for each corner, but this list has %lld", 3 * CORNER, (long long)l->len);
    Picture *p = file->len ? picture_get(file, line) : NULL;
    for (Picture *q = p; q && (q->w > 1 || q->h > 1);) q = picture_half(q); // for what is far away
    double s = game.scale;
    Op *o = NULL;
    for (int64_t i = 0; i < l->len; i += 3 * CORNER) {
        const double *c = l->data + i;
        double x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9, sum = 0;
        int front = 0, flat = 0, glass = light;
        for (int k = 0; k < 3; k++, c += CORNER) {
            x0 = fmin(x0, c[0]), x1 = fmax(x1, c[0]), y0 = fmin(y0, c[1]), y1 = fmax(y1, c[1]);
            front += c[2] > 0, flat += c[2] == 0, glass |= c[6] < 1;
            for (int n = 0; n < CORNER; n++) sum += fabs(c[n]);
        }
        // not a number, too far, out of sight, or with a corner behind the eye
        if (!(sum < 1e9) || (front < 3 && flat < 3) || x1 * s < game.x0 || y1 * s < game.y0 || x0 * s > game.x1 || y0 * s > game.y1) continue;
        int how = flat ? FLAT : glass ? THROUGH : SOLID;
        if (!o || o->triangles.how != how) {
            if (ops.corners_n > (size_t)1 << 24) draw_now();
            if (!(o = op_new(TRIANGLES, game.x0, game.y0, game.x1, game.y1, (Paint){0, 255}))) return;
            ops.points -= (double)(game.x1 - game.x0) * (game.y1 - game.y0);
            o->triangles.p = p, o->triangles.how = how, o->triangles.first = ops.corners_n / CORNER;
            if (how != FLAT && !ops.deep) ops.deep = 1;
        }
        if (ops.corners_n + 3 * CORNER > ops.corners_max) {
            ops.corners_max = ops.corners_max * 2 + 9216;
            if (!(ops.corners = realloc(ops.corners, ops.corners_max * sizeof(float)))) out_of_memory();
        }
        float *to = ops.corners + ops.corners_n;
        for (c = l->data + i; c < l->data + i + 3 * CORNER; c += CORNER, to += CORNER) {
            to[0] = (float)(c[0] * s), to[1] = (float)(c[1] * s), to[2] = flat ? 1 : (float)(1 / fmax(c[2], 1e-3));
            for (int k = 3; k < 6; k++) to[k] = (float)(fmax(c[k], 0) / 255);
            to[6] = (float)fmax(0, fmin(1, c[6])) * (light ? -1 : how == SOLID ? 2 : 1); // below 0: light, 2: solid
            to[7] = (float)c[7], to[8] = (float)c[8];
        }
        ops.corners_n += 3 * CORNER;
        o->triangles.n += 3;
        ops.points += fmin(x1 - x0, game.w) * fmin(y1 - y0, game.h) * s * s / 2 + 50;
    }
    KEEP(l);
}

static float *far_away; // for each point, 1 / distance of what is there

// The color of a picture at (u, v), from 0 to 1. Beyond that, it starts again.
static uint32_t tile_color(const Picture *p, float u, float v) {
    float x = (u - floorf(u)) * (float)p->w - .5f, y = (v - floorf(v)) * (float)p->h - .5f;
    int x0 = (int)floorf(x), y0 = (int)floorf(y), x1 = x0 + 1 < p->w ? x0 + 1 : 0, y1 = y0 + 1 < p->h ? y0 + 1 : 0;
    uint32_t f = (uint32_t)((x - (float)x0) * 256), g = (uint32_t)((y - (float)y0) * 256);
    const uint32_t *a = p->px + (size_t)(y0 < 0 ? p->h - 1 : y0) * (size_t)p->w, *b = p->px + (size_t)y1 * (size_t)p->w;
    if (x0 < 0) x0 = p->w - 1;
    return color_mix(color_mix(a[x0], a[x1], f), color_mix(b[x0], b[x1], f), g);
}
INLINE float to_byte(float v) { return fminf(fmaxf(v, 0), 1) * 255 + .5f; }
// Fills a part of a row. Once they are divided by the distance, the values change in a regular way
// on the screen: `v` has them at the first point (1, red, green...), `by` is the change for one point.
static void span_plain(uint32_t *restrict px, float *restrict deep, int n, const float *restrict v, const float *restrict by) {
    float w = v[0], r = v[1], g = v[2], b = v[3], w1 = by[0], r1 = by[1], g1 = by[2], b1 = by[3];
#define MIXED(i) \
    float k = (float)i, d = w + k * w1, z = 1 / d; \
    uint32_t c = (uint32_t)(int)to_byte((r + k * r1) * z) << 16 | (uint32_t)(int)to_byte((g + k * g1) * z) << 8 | (uint32_t)(int)to_byte((b + k * b1) * z)
    if (!deep)
        for (int i = 0; i < n; i++) {
            MIXED(i);
            px[i] = c;
        }
    else
        for (int i = 0; i < n; i++) { // without `if`, so that the processor does several points at once
            MIXED(i);
            int seen = d > deep[i];
            px[i] = seen ? c : px[i];
            deep[i] = seen ? d : deep[i];
        }
#undef MIXED
}
static void span_all(uint32_t *px, float *deep, int n, const float *v, const float *by, const Picture *p, int how) {
    for (int i = 0; i < n; i++) {
        float k = (float)i, d = v[0] + k * by[0], z = 1 / d;
        if (how != FLAT && !(d > deep[i])) continue;
        uint32_t t = p ? tile_color(p, (v[5] + k * by[5]) * z, (v[6] + k * by[6]) * z) : 0xffffffff;
        float a = (v[4] + k * by[4]) * z, o = fminf(fabsf(a), 1);
        uint32_t c = (uint32_t)((float)(t >> 24) * o + .5f) << 24;
        if (!c || (how == SOLID && t >> 31 == 0)) continue; // a hole in the picture
        for (int m = 1, at = 16; m < 4; m++, at -= 8) c |= (uint32_t)(fminf(fmaxf((v[m] + k * by[m]) * z, 0) * (float)(t >> at & 255), (float)(t >> 24)) * o + .5f) << at;
        if (how == SOLID) deep[i] = d;
        if (a >= 0) color_over(&px[i], c);
        else { // light: it adds itself
            uint32_t rb = (px[i] & 0xff00ff) + (c & 0xff00ff), g = (px[i] & 0xff00) + (c & 0xff00);
            px[i] = (rb & 0x1000000 ? 0xff0000 : rb & 0xff0000) | (rb & 0x100 ? 0xff : rb & 0xff) | (g & 0x10000 ? 0xff00 : g);
        }
    }
}
static double edge_at(const float *a, const float *b, double y) { // where the line from a to b crosses y
    if (a[1] > b[1]) { // always the same way, so that two triangles that touch leave no hole
        const float *swap = a;
        a = b, b = swap;
    }
    return a[0] + (y - a[1]) * ((double)b[0] - a[0]) / ((double)b[1] - a[1]);
}
static void triangle_paint(const Op *o, const float *a, int y0, int y1) {
    const float *b = a + CORNER, *c = b + CORNER;
    float low = fminf(a[1], fminf(b[1], c[1])), high = fmaxf(a[1], fmaxf(b[1], c[1]));
    if (high <= (float)y0 || low >= (float)y1) return;
    double bx = (double)b[0] - a[0], by = (double)b[1] - a[1], cx = (double)c[0] - a[0], cy = (double)c[1] - a[1], area = bx * cy - cx * by;
    if (fabs(area) < 1e-6) return;
    double at[7], right[7], down[7];
    for (int k = 0; k < 7; k++) {
        double va = k ? (double)a[k + 2] * a[2] : a[2], vb = (k ? (double)b[k + 2] * b[2] : b[2]) - va, vc = (k ? (double)c[k + 2] * c[2] : c[2]) - va;
        at[k] = va, right[k] = (vb * cy - vc * by) / area, down[k] = (vc * bx - vb * cx) / area;
    }
    float step[7], v[7];
    for (int k = 0; k < 7; k++) step[k] = (float)right[k];
    int plain = !o->triangles.p && (o->triangles.how == SOLID || (o->triangles.how == FLAT && a[6] == 1 && b[6] == 1 && c[6] == 1));
    y0 = (int)fmax(y0, ceil(low - .5)), y1 = (int)fmin(y1, ceil(high - .5));
    for (int j = y0; j < y1; j++) {
        double y = j + .5, left = 1e9, end = -1e9;
        for (int k = 0; k < 3; k++) {
            const float *p = a + k * CORNER, *q = a + (k + 1) % 3 * CORNER;
            if ((p[1] <= y) == (q[1] <= y)) continue;
            double x = edge_at(p, q, y);
            left = fmin(left, x), end = fmax(end, x);
        }
        int x0 = (int)fmin(o->x1, fmax(o->x0, ceil(left - .5))), x1 = (int)fmax(x0, fmin(o->x1, ceil(end - .5)));
        if (x0 >= x1) continue;
        double dx = x0 + .5 - a[0], dy = y - a[1];
        for (int k = 0; k < 7; k++) v[k] = (float)(at[k] + dx * right[k] + dy * down[k]);
        uint32_t *px = game_at(x0, j);
        float *deep = o->triangles.how != FLAT ? far_away + (px - game.px) : NULL;
        if (plain) {
            span_plain(px, deep, x1 - x0, v, step);
            continue;
        }
        const Picture *p = o->triangles.p;
        if (p) { // from afar, a smaller copy: how many of its points are in one point here, in the middle of the row?
            double m = (x1 - x0) / 2., w = v[0] + m * right[0], most = 0;
            for (int k = 5; k < 7; k++) {
                double t = (v[k] + m * right[k]) / w, size = k == 5 ? p->w : p->h;
                most = fmax(most, fmax(fabs(right[k] - t * right[0]), fabs(down[k] - t * down[0])) / w * size);
            }
            for (; most > 1.5 && p->half; most /= 2) p = p->half;
        }
        span_all(px, deep, x1 - x0, v, step, p, o->triangles.how);
    }
}

// ---------------------------------------------------------------- game: painting the list

static size_t bands;
static void band_paint(size_t band) {
    int y0 = (int)((size_t)game.ph * band / bands), y1 = (int)((size_t)game.ph * (band + 1) / bands);
    uint32_t *room = NULL;
    if (ops.deep == 1) memset(far_away + (size_t)y0 * (size_t)game.pw, 0, (size_t)(y1 - y0) * (size_t)game.pw * sizeof(float));
    for (const Op *o = ops.list, *end = o + ops.n; o < end; o++) {
        int a = o->y0 > y0 ? o->y0 : y0, b = o->y1 < y1 ? o->y1 : y1;
        if (a >= b) continue;
        switch (o->kind) {
        case CLEAR: fill(game.px, a * game.pw, b * game.pw, o->rgb, 255); break;
        case PIXELS: pixels_paint(o, a, b); break;
        case BOX: rect_paint(o, a, b); break;
        case CIRCLE: circle_paint(o, a, b); break;
        case LINE: line_paint(o, a, b); break;
        case LETTER: letter_paint(o, a, b); break;
        case IMAGE:
            if (!room && !(room = malloc((size_t)game.pw * 16))) out_of_memory();
            image_paint(o, a, b, room);
            break;
        case TRIANGLES:
            for (size_t k = 0; k < o->triangles.n; k += 3) triangle_paint(o, ops.corners + (o->triangles.first + k) * CORNER, a, b);
            break;
        }
    }
    free(room);
}
static void draw_now(void) {
    if (!ops.n) return;
    if (!card_draw()) {
        static size_t far_n;
        size_t n = (size_t)game.pw * (size_t)game.ph;
        if (ops.deep && n != far_n) {
            free(far_away);
            if (!(far_away = calloc(n, sizeof(float)))) out_of_memory();
            far_n = n;
        }
        // to wake the other cores takes longer than to paint a few points
        bands = ops.points < 200000 ? 1 : (size_t)(game.ph < 16 * 40 ? game.ph / 16 + 1 : 40);
        if (bands == 1) band_paint(0);
        else sys_share(band_paint, bands);
    }
    ops.n = 0;
    ops.points = 0;
    ops.corners_n = 0;
    if (ops.deep) ops.deep = 2;
}
static void draw_here(void) {
    draw_now();
    card_read();
}
static void draw_new(void) {
    ops.deep = 0;
    card_next();
}

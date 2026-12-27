// ---------------------------------------------------------------- game: pictures (PNG and JPEG)
// The files may be damaged, or made to do harm: every length is checked.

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

struct Picture {
    char *name;
    int w, h;
    uint32_t *px; // with the opacity in the high bits, and the colors already multiplied by it
    Picture *half; // two times smaller, to shrink it well. Made when it is needed
    Picture *next;
    void *card[2]; // the same in the graphics card: alone, and with all its smaller copies
};
static Picture *pictures;
#define POINTS_MAX (1 << 26) // 8192 x 8192: more would take a lot of memory

static uint32_t read_u32(const uint8_t *p) { return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3]; }
static const char *png_read(const uint8_t *d, size_t size, Picture *pic) { // NULL, or what is wrong
    if (size < 33 || memcmp(d, "\x89PNG\r\n\x1a\n", 8)) return "save it as PNG or JPEG";
    uint32_t w = read_u32(d + 16), h = read_u32(d + 20), palette[256];
    int depth = d[24], kind = d[25];
    int parts = kind == 0 || kind == 3 ? 1 : kind == 2 ? 3 : kind == 4 ? 2 : kind == 6 ? 4 : 0;
    if (d[28]) return "save it without \"interlace\"";
    if (!parts || !w || !h || w > 16384 || h > 16384 || !(depth == 8 || depth == 16 || ((kind == 0 || kind == 3) && (depth == 1 || depth == 2 || depth == 4))))
        return "this kind of PNG is not known";
    if ((uint64_t)w * h > POINTS_MAX) return "it is too big: 64 million points at most";
    for (int i = 0; i < 256; i++) palette[i] = 0xff000000;
    size_t step = ((size_t)parts * (size_t)depth + 7) / 8, row = ((size_t)w * (size_t)parts * (size_t)depth + 7) / 8, all = (row + 1) * h;
    if (all / 1100 > size) return "it is damaged"; // nothing can be packed that much
    uint8_t *z = malloc(size), *raw = NULL;
    if (!z) out_of_memory();
    size_t zn = 0;
    int64_t see_through = -1; // for pictures without opacity: a color that is not shown
    for (size_t at = 8; at + 12 <= size;) {
        size_t n = read_u32(d + at);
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

// JPEG: the picture is cut in blocks of 8 x 8 points, and each block is a sum of 64 waves. The file
// has the size of each wave; `progressive` files give them little by little, in several passes.
typedef struct {
    uint16_t fast[512]; // the letters of 9 bits at most: length and value
    int32_t most[18], shift[18];
    uint8_t value[256];
} JHuff;
typedef struct {
    int id, across, down, quant; // blocks for each group of blocks (MCU)
    int w, h;                    // its size in points
    int bw, bh, row, rows;       // in blocks: what is seen, and what is stored
    int16_t *waves;
    uint8_t *px;
    int dc, huff_dc, huff_ac;
} JPart;
typedef struct {
    const uint8_t *p, *end;
    uint64_t bits;
    int have, fake; // bits ready, and how many of them are after the end
    int bad, w, h, n, progressive, most_across, most_down, restart, turned, adobe;
    uint16_t quant[4][64];
    JHuff huff[2][4];
    JPart part[3];
    int from, to, high, low, run; // the waves of this pass, and its bits
} Jpeg;
static const uint8_t jpeg_order[64] = {0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
                                       35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63};

static uint32_t jpeg_look(Jpeg *j, int n) { // the next n bits (16 at most), that stay there
    while (j->have < n) {
        uint32_t b = 0;
        if (j->p < j->end && (*j->p != 0xFF || (j->end - j->p > 1 && !j->p[1]))) {
            b = *j->p;
            j->p += b == 0xFF ? 2 : 1;
        } else j->fake += 8;
        j->bits = j->bits << 8 | b;
        j->have += 8;
    }
    return (uint32_t)(j->bits >> (j->have - n)) & ((1u << n) - 1);
}
static uint32_t jpeg_bits(Jpeg *j, int n) {
    if (!n) return 0;
    uint32_t v = jpeg_look(j, n);
    j->have -= n;
    if (j->have < j->fake) j->bad = 1;
    return v;
}
static int jpeg_number(Jpeg *j, int n) { // n bits: the small half is for the negative numbers
    int v = (int)jpeg_bits(j, n);
    return n && v < 1 << (n - 1) ? v - (1 << n) + 1 : v;
}
static int jpeg_huff(Jpeg *j, const JHuff *h) {
    uint32_t v = jpeg_look(j, 16);
    int f = h->fast[v >> 7];
    if (f) {
        jpeg_bits(j, f >> 8);
        return f & 255;
    }
    for (int n = 10; n <= 16; n++)
        if ((int32_t)(v >> (16 - n)) < h->most[n]) {
            jpeg_bits(j, n);
            return h->value[((int32_t)(v >> (16 - n)) + h->shift[n]) & 255];
        }
    j->bad = 1;
    return 0;
}
static int jpeg_huff_make(JHuff *h, const uint8_t *count, const uint8_t *value, int all) {
    memset(h, 0, sizeof *h);
    memcpy(h->value, value, (size_t)all);
    int code = 0, k = 0;
    for (int n = 1; n <= 16; n++, code <<= 1) {
        h->shift[n] = k - code;
        for (int i = 0; i < count[n - 1]; i++, k++, code++) {
            if (code >= 1 << n) return 0;
            if (n <= 9)
                for (int x = code << (9 - n), last = x + (1 << (9 - n)); x < last; x++) h->fast[x] = (uint16_t)(n << 8 | value[k]);
        }
        h->most[n] = code;
    }
    return 1;
}
static void jpeg_block(Jpeg *j, JPart *c, int16_t *b) { // reads what this pass has for one block
    const JHuff *ac = &j->huff[1][c->huff_ac];
    int k = j->from, bit = 1 << j->low;
    if (k == 0) {
        if (j->high) b[0] = (int16_t)(b[0] | (jpeg_bits(j, 1) ? bit : 0));
        else {
            int n = jpeg_huff(j, &j->huff[0][c->huff_dc]);
            if (n > 15) j->bad = 1, n = 0;
            c->dc = (int16_t)(c->dc + jpeg_number(j, n));
            b[0] = (int16_t)(c->dc * bit);
        }
        k = 1;
    }
    if (k > j->to) return;
    if (!j->high) {
        if (j->run) {
            j->run--;
            return;
        }
        while (k <= j->to && !j->bad) {
            int v = jpeg_huff(j, ac), zeros = v >> 4, n = v & 15;
            if (n) {
                if ((k += zeros) > j->to) j->bad = 1;
                else b[jpeg_order[k++]] = (int16_t)(jpeg_number(j, n) * bit);
            } else if (zeros == 15) k += 16;
            else {
                if (zeros) j->run = (1 << zeros) - 1 + (int)jpeg_bits(j, zeros);
                return;
            }
        }
        return;
    }
    // one more bit for the waves that are known, and new waves between them
    while (k <= j->to && !j->bad) {
        int zeros = 64, new = 0;
        if (!j->run) {
            int v = jpeg_huff(j, ac);
            zeros = v >> 4;
            if (v & 15) new = jpeg_bits(j, 1) ? bit : -bit;
            else if (zeros < 15) {
                j->run = 1 << zeros;
                if (zeros) j->run += (int)jpeg_bits(j, zeros);
                zeros = 64;
            }
        }
        for (; k <= j->to && !j->bad; k++) {
            int16_t *w = &b[jpeg_order[k]];
            if (*w) {
                if (jpeg_bits(j, 1) && !(abs(*w) & bit)) *w = (int16_t)(*w + (*w > 0 ? bit : -bit));
            } else if (zeros-- == 0) {
                if (new) *w = (int16_t)new;
                k++;
                break;
            }
        }
    }
    if (j->run) j->run--;
}
static int jpeg_scan(Jpeg *j, const uint8_t *d, size_t n) { // one pass
    int parts = n ? d[0] : 0;
    JPart *list[3];
    if (parts < 1 || parts > j->n || n < (size_t)parts * 2 + 4) return 0;
    for (int i = 0; i < parts; i++) {
        list[i] = NULL;
        for (int k = 0; k < j->n; k++)
            if (j->part[k].id == d[1 + i * 2]) list[i] = &j->part[k];
        for (int k = 0; k < i; k++)
            if (list[k] == list[i]) return 0;
        if (!list[i] || (list[i]->huff_dc = d[2 + i * 2] >> 4) > 3 || (list[i]->huff_ac = d[2 + i * 2] & 15) > 3) return 0;
    }
    d += 1 + parts * 2;
    j->from = d[0], j->to = d[1], j->high = d[2] >> 4, j->low = d[2] & 15;
    if (!j->progressive) j->from = j->high = j->low = 0, j->to = 63;
    else if (j->from > j->to || j->to > 63 || j->low > 13 || (j->from ? parts > 1 : j->to > 0)) return 0;
    int across = (j->w + 8 * j->most_across - 1) / (8 * j->most_across), down = (j->h + 8 * j->most_down - 1) / (8 * j->most_down);
    if (parts == 1) across = list[0]->bw, down = list[0]->bh; // one part alone: its blocks one after the other
    j->have = j->fake = j->run = 0;
    for (int i = 0; i < parts; i++) list[i]->dc = 0;
    for (int64_t y = 0, turn = 0; y < down; y++)
        for (int x = 0; x < across; x++, turn++) {
            if (j->restart && turn && turn % j->restart == 0) { // a mark in the file, to start again after a mistake
                j->have = j->fake = j->run = 0;
                if (j->end - j->p < 2 || j->p[0] != 0xFF || (j->p[1] & 0xF8) != 0xD0) return 0;
                j->p += 2;
                for (int i = 0; i < parts; i++) list[i]->dc = 0;
            }
            for (int i = 0; i < parts; i++) {
                JPart *c = list[i];
                int a = parts == 1 ? 1 : c->across, b = parts == 1 ? 1 : c->down;
                for (int k = 0; k < a * b; k++) jpeg_block(j, c, c->waves + ((size_t)(y * b + k / a) * (size_t)c->row + (size_t)(x * a + k % a)) * 64);
            }
            if (j->bad) return 0;
        }
    while (j->p < j->end && !(j->p[0] == 0xFF && j->end - j->p > 1 && j->p[1] && (j->p[1] & 0xF8) != 0xD0)) j->p++; // up to the next mark
    return 1;
}
static void jpeg_waves(float *restrict v, float *restrict out) { // adds the waves of 8 columns; the result is turned
    for (int i = 0; i < 8; i++) {
        float a = v[16 + i], b = v[48 + i], z = (a + b) * .541196100f, e2 = z - b * 1.847759065f, e3 = z + a * .765366865f;
        float e0 = v[i] + v[32 + i], e1 = v[i] - v[32 + i];
        float x0 = e0 + e3, x3 = e0 - e3, x1 = e1 + e2, x2 = e1 - e2;
        float t0 = v[56 + i], t1 = v[40 + i], t2 = v[24 + i], t3 = v[8 + i];
        float p3 = t0 + t2, p4 = t1 + t3, p1 = t0 + t3, p2 = t1 + t2, p5 = (p3 + p4) * 1.175875602f;
        p1 = p5 - p1 * .899976223f, p2 = p5 - p2 * 2.562915447f, p3 *= -1.961570560f, p4 *= -.390180644f;
        t3 = t3 * 1.501321110f + p1 + p4, t2 = t2 * 3.072711026f + p2 + p3, t1 = t1 * 2.053119869f + p2 + p4, t0 = t0 * .298631336f + p1 + p3;
        out[i * 8] = x0 + t3, out[i * 8 + 7] = x0 - t3, out[i * 8 + 1] = x1 + t2, out[i * 8 + 6] = x1 - t2;
        out[i * 8 + 2] = x2 + t1, out[i * 8 + 5] = x2 - t1, out[i * 8 + 3] = x3 + t0, out[i * 8 + 4] = x3 - t0;
    }
}
static uint8_t jpeg_byte(float v) { return v <= 0 ? 0 : v >= 255 ? 255 : (uint8_t)(v + .5f); }
static void jpeg_points(JPart *c, const uint16_t *quant) {
    if (!(c->px = malloc((size_t)c->row * (size_t)c->rows * 64))) out_of_memory();
    size_t wide = (size_t)c->row * 8;
    for (int y = 0; y < c->bh; y++)
        for (int x = 0; x < c->bw; x++) {
            int16_t *w = c->waves + ((size_t)y * (size_t)c->row + (size_t)x) * 64;
            float a[64], b[64];
            for (int i = 0; i < 64; i++) a[i] = (float)w[i] * (float)quant[i];
            jpeg_waves(a, b);
            jpeg_waves(b, a);
            uint8_t *to = c->px + (size_t)y * 8 * wide + (size_t)x * 8;
            for (int i = 0; i < 64; i++) to[(size_t)(i / 8) * wide + (size_t)(i % 8)] = jpeg_byte(a[i] / 8 + 128);
        }
}
// One row of a part, stretched to the width of the picture.
static void jpeg_row(const Jpeg *j, const JPart *c, int y, uint8_t *out) {
    size_t wide = (size_t)c->row * 8;
    if (c->across == j->most_across && c->down == j->most_down) {
        memcpy(out, c->px + (size_t)y * wide, (size_t)j->w);
        return;
    }
    // where the middle of the point falls, in 1/256 of the points of this part
    int at = ((2 * y + 1) * c->down * 128) / j->most_down - 128, f = at & 255, y0 = at >> 8, y1 = y0 + 1;
    const uint8_t *a = c->px + (size_t)(y0 < 0 ? 0 : y0 >= c->h ? c->h - 1 : y0) * wide, *b = c->px + (size_t)(y1 >= c->h ? c->h - 1 : y1) * wide;
    for (int x = 0; x < j->w; x++) {
        int from = ((2 * x + 1) * c->across * 128) / j->most_across - 128, g = from & 255, x0 = from >> 8, x1 = x0 + 1;
        x0 = x0 < 0 ? 0 : x0 >= c->w ? c->w - 1 : x0, x1 = x1 >= c->w ? c->w - 1 : x1;
        out[x] = (uint8_t)(((a[x0] * (256 - f) + b[x0] * f) * (256 - g) + (a[x1] * (256 - f) + b[x1] * f) * g + 32768) >> 16);
    }
}
// Phones write the picture as the camera sees it, and next to it (in "Exif") how it was held: 1 to 8.
static int jpeg_held(const uint8_t *d, size_t n) {
    if (n < 14 || memcmp(d, "Exif\0", 6)) return 1;
    d += 6, n -= 6;
    int small_first = d[0] == 'I';
#define EXIF2(at) (small_first ? d[at] | d[(at) + 1] << 8 : d[at] << 8 | d[(at) + 1])
    if (EXIF2(small_first ? 6 : 4)) return 1; // the list is far away
    size_t at = (size_t)EXIF2(small_first ? 4 : 6);
    if (at + 2 > n) return 1;
    for (int left = EXIF2(at); left && at + 14 <= n; left--, at += 12)
        if (EXIF2(at + 2) == 0x0112) return EXIF2(at + 10) >= 1 && EXIF2(at + 10) <= 8 ? EXIF2(at + 10) : 1;
#undef EXIF2
    return 1;
}
static const char *jpeg_start(Jpeg *j, const uint8_t *d, size_t n, size_t size) { // the size and the parts
    if (j->n || n < 6) return "it is damaged";
    if (d[0] != 8) return "this kind of JPEG is not known";
    j->h = d[1] << 8 | d[2], j->w = d[3] << 8 | d[4];
    int parts = d[5];
    if (parts == 4) return "it has colors for a printer (CMYK): save it with normal colors (RGB)";
    if (!j->w || !j->h || (parts != 1 && parts != 3) || n < 6 + (size_t)parts * 3) return "it is damaged";
    if ((int64_t)j->w * j->h > POINTS_MAX || j->w > 16384 || j->h > 16384) return "it is too big: 64 million points at most";
    j->most_across = j->most_down = 1;
    for (int i = 0; i < parts; i++) {
        JPart *c = &j->part[i];
        c->id = d[6 + i * 3], c->across = d[7 + i * 3] >> 4, c->down = d[7 + i * 3] & 15, c->quant = d[8 + i * 3];
        if (c->across < 1 || c->across > 4 || c->down < 1 || c->down > 4 || c->quant > 3) return "it is damaged";
        if (c->across > j->most_across) j->most_across = c->across;
        if (c->down > j->most_down) j->most_down = c->down;
    }
    if (parts == 1) j->part[0].across = j->part[0].down = j->most_across = j->most_down = 1;
    size_t all = 0;
    for (int i = 0; i < parts; i++) {
        JPart *c = &j->part[i];
        c->w = (j->w * c->across + j->most_across - 1) / j->most_across, c->h = (j->h * c->down + j->most_down - 1) / j->most_down;
        c->bw = (c->w + 7) / 8, c->bh = (c->h + 7) / 8;
        c->row = (j->w + 8 * j->most_across - 1) / (8 * j->most_across) * c->across, c->rows = (j->h + 8 * j->most_down - 1) / (8 * j->most_down) * c->down;
        all += (size_t)c->row * (size_t)c->rows;
    }
    if (all / 8 > size) return "it is damaged"; // a block takes at least one bit
    j->n = parts;
    for (int i = 0; i < parts; i++)
        if (!(j->part[i].waves = calloc((size_t)j->part[i].row * (size_t)j->part[i].rows, 128))) out_of_memory();
    return NULL;
}
static const char *jpeg_marks(Jpeg *j, size_t size) { // reads the whole file, one mark after the other
    static const char *const damaged = "it is damaged";
    int passes = 0;
    for (j->p += 2; j->end - j->p >= 2;) {
        if (*j->p != 0xFF) return passes ? NULL : damaged;
        int mark = *++j->p;
        if (mark == 0xFF) continue; // filling
        j->p++;
        if (mark == 0xD9) break; // the end
        if (mark == 1 || (mark >= 0xD0 && mark <= 0xD8)) continue;
        if (j->end - j->p < 2) return damaged;
        size_t n = (size_t)(j->p[0] << 8 | j->p[1]);
        if (n < 2 || n > (size_t)(j->end - j->p)) return damaged;
        const uint8_t *d = j->p + 2;
        j->p += n;
        n -= 2;
        if (mark == 0xDB) { // the precision of each wave
            while (n) {
                int big = d[0] >> 4, k = d[0] & 15;
                size_t len = big ? 129 : 65;
                if (big > 1 || k > 3 || n < len) return damaged;
                for (int i = 0; i < 64; i++) j->quant[k][jpeg_order[i]] = big ? (uint16_t)(d[1 + i * 2] << 8 | d[2 + i * 2]) : d[1 + i];
                d += len, n -= len;
            }
        } else if (mark == 0xC4) { // short codes for the numbers that come often
            while (n) {
                int all = 0;
                if (n < 17 || d[0] >> 4 > 1 || (d[0] & 15) > 3) return damaged;
                for (int i = 1; i <= 16; i++) all += d[i];
                if (all > 256 || n < 17 + (size_t)all || !jpeg_huff_make(&j->huff[d[0] >> 4][d[0] & 15], d + 1, d + 17, all)) return damaged;
                d += 17 + all, n -= 17 + (size_t)all;
            }
        } else if (mark >= 0xC0 && mark <= 0xC2) {
            j->progressive = mark == 0xC2;
            const char *bad = jpeg_start(j, d, n, size);
            if (bad) return bad;
        } else if (mark > 0xC2 && mark < 0xD0 && mark != 0xC8) return "this kind of JPEG is not known";
        else if (mark == 0xDD) {
            if (n < 2) return damaged;
            j->restart = d[0] << 8 | d[1];
        } else if (mark == 0xE1) {
            if (j->turned == 1) j->turned = jpeg_held(d, n);
        } else if (mark == 0xEE && n >= 12 && !memcmp(d, "Adobe", 5)) j->adobe = 1 + d[11];
        else if (mark == 0xDA) {
            if (!j->n || ++passes > 200 || !jpeg_scan(j, d, n)) return damaged;
        }
    }
    return passes ? NULL : damaged;
}
static const char *jpeg_read(const uint8_t *d, size_t size, Picture *pic) { // NULL, or what is wrong
    Jpeg *j = calloc(1, sizeof *j);
    if (!j) out_of_memory();
    j->p = d, j->end = d + size, j->turned = 1;
    const char *bad = jpeg_marks(j, size);
    if (!bad) {
        int w = j->w, h = j->h, t = j->turned;
        uint8_t *rows = malloc((size_t)w * 3);
        pic->px = malloc((size_t)w * (size_t)h * 4);
        if (!rows || !pic->px) out_of_memory();
        for (int i = 0; i < j->n; i++) {
            jpeg_points(&j->part[i], j->quant[j->part[i].quant]);
            free(j->part[i].waves);
            j->part[i].waves = NULL;
        }
        // where a point goes when the picture is turned
        int64_t right = t < 3 ? 1 : t < 5 ? -1 : h, down = w;
        if (t == 2 || t == 3) right = -1;
        if (t == 4) right = 1;
        if (t == 3 || t == 4) down = -w;
        if (t >= 5) right = t == 5 || t == 6 ? h : -h, down = t == 5 || t == 8 ? 1 : -1;
        int64_t first = (right < 0 ? -right * (w - 1) : 0) + (down < 0 ? -down * (h - 1) : 0);
        int plain = j->n == 3 && (j->adobe == 1 || (!j->adobe && j->part[0].id == 'R' && j->part[1].id == 'G' && j->part[2].id == 'B'));
        for (int y = 0; y < h; y++) {
            for (int i = 0; i < j->n; i++) jpeg_row(j, &j->part[i], y, rows + (size_t)w * (size_t)i);
            uint8_t *a = rows, *b = a + w, *c = b + w;
            uint32_t *to = pic->px + first + y * down;
            for (int x = 0; x < w; x++, to += x < w ? right : 0) {
                if (j->n == 1) *to = 0xff000000 | (uint32_t)a[x] * 0x10101;
                else if (plain) *to = 0xff000000 | (uint32_t)a[x] << 16 | (uint32_t)b[x] << 8 | c[x];
                else { // light, blue, red
                    float l = a[x], u = b[x] - 128.0f, v = c[x] - 128.0f;
                    *to = 0xff000000 | (uint32_t)jpeg_byte(l + 1.402f * v) << 16 | (uint32_t)jpeg_byte(l - .344136f * u - .714136f * v) << 8 | jpeg_byte(l + 1.772f * u);
                }
            }
        }
        free(rows);
        pic->w = t < 5 ? w : h;
        pic->h = t < 5 ? h : w;
    }
    for (int i = 0; i < 3; i++) free(j->part[i].waves), free(j->part[i].px);
    free(j);
    return bad;
}

static const char *picture_read(const uint8_t *d, size_t size, Picture *pic) {
    if (size > 3 && d[0] == 0xFF && d[1] == 0xD8) return jpeg_read(d, size, pic);
    const char *bad = png_read(d, size, pic);
    if (bad) return bad;
    for (size_t i = 0, n = (size_t)pic->w * (size_t)pic->h; i < n; i++) {
        uint32_t c = pic->px[i], a = c >> 24;
        if (a < 255) pic->px[i] = a << 24 | ((c >> 16 & 255) * a / 255) << 16 | ((c >> 8 & 255) * a / 255) << 8 | (c & 255) * a / 255;
    }
    return NULL;
}
static Picture *picture_find(Text *name) {
    for (Picture *p = pictures; p; p = p->next)
        if (strlen(p->name) == (size_t)name->len && !memcmp(p->name, name->data, (size_t)name->len)) return p;
    return NULL;
}
static Picture *picture_add(Text *name, Picture new) {
    Picture *p = malloc(sizeof *p);
    if (!p || !(new.name = calloc((size_t)name->len + 1, 1))) out_of_memory();
    memcpy(new.name, name->data, (size_t)name->len);
    new.next = pictures;
    *p = new;
    return pictures = p;
}
static Picture *picture_get(Text *file, int line) { // read once
    Picture *known = picture_find(file);
    if (known) return known;
    Text *t = read_file(file, line);
    Picture new = {0};
    const char *bad = picture_read((const uint8_t *)t->data, (size_t)t->len, &new);
    KEEP(t);
    if (bad) fail(line, "can't use the picture \"%.*s\": %s", (int)(file->len > 200 ? 200 : file->len), file->data, bad);
    return picture_add(file, new);
}
static void picture_check(ListI *l, int64_t w, int64_t h, int line) {
    if (w < 1 || h < 1 || w > 8192 || h > 8192) fail(line, "a picture can't have the size %lld x %lld", (long long)w, (long long)h);
    if (l->len != w * h)
        fail(line, "a picture of %lld x %lld needs %lld colors, but this list has %lld", (long long)w, (long long)h, (long long)(w * h), (long long)l->len);
}
// A picture that the program computed. The same name again: it changes.
static void game_make_picture(Text *name, ListI *l, int64_t w, int64_t h, int line) {
    picture_check(l, w, h, line);
    if (!name->len) fail(line, "a picture needs a name");
    Picture new = {.w = (int)w, .h = (int)h, .px = malloc((size_t)l->len * 4)}, *p = picture_find(name);
    if (!new.px) out_of_memory();
    for (int64_t i = 0; i < l->len; i++) new.px[i] = 0xff000000 | (uint32_t)l->data[i];
    KEEP(l);
    if (!p) {
        picture_add(name, new);
        return;
    }
    draw_now(); // what is already drawn shows the old one
    card_forget(p);
    for (Picture *h = p->half, *next; h; h = next) next = h->half, card_forget(h), free(h->px), free(h);
    free(p->px);
    p->w = new.w, p->h = new.h, p->px = new.px, p->half = NULL;
}
static Picture *picture_half(Picture *p) {
    if (p->half) return p->half;
    Picture *h = calloc(1, sizeof *h);
    if (!h) out_of_memory();
    h->w = (p->w + 1) / 2, h->h = (p->h + 1) / 2;
    if (!(h->px = malloc((size_t)h->w * (size_t)h->h * 4))) out_of_memory();
    for (int y = 0; y < h->h; y++)
        for (int x = 0; x < h->w; x++) {
            uint32_t *a = p->px + (size_t)y * 2 * (size_t)p->w + x * 2, *b = y * 2 + 1 < p->h ? a + p->w : a;
            int r = x * 2 + 1 < p->w;
#define SUM(shift) ((((a[0] >> (shift) & 255) + (a[r] >> (shift) & 255) + (b[0] >> (shift) & 255) + (b[r] >> (shift) & 255) + 2) / 4) << (shift))
            h->px[(size_t)y * (size_t)h->w + (size_t)x] = SUM(24) | SUM(16) | SUM(8) | SUM(0);
#undef SUM
        }
    return p->half = h;
}
static int64_t game_image_size(Text *file, uint8_t wide, int line) { return wide ? picture_get(file, line)->w : picture_get(file, line)->h; }

INLINE uint32_t color_mix(uint32_t a, uint32_t b, uint32_t k) { // k: 0 (only a) to 256 (only b)
    return ((((a & 0xff00ff) * (256 - k) + (b & 0xff00ff) * k) >> 8) & 0xff00ff) | (((a >> 8 & 0xff00ff) * (256 - k) + (b >> 8 & 0xff00ff) * k) & 0xff00ff00);
}
INLINE void color_over(uint32_t *p, uint32_t c) { // c is already multiplied by its opacity
    uint32_t a = c >> 24, n = 256 - (a + (a >> 7)), o = *p;
    *p = (c & 0xffffff) + ((((o & 0xff00ff) * n >> 8) & 0xff00ff) | (((o & 0xff00) * n >> 8) & 0xff00));
}

static void image_paint(const Op *o, int y0, int y1) {
    const Picture *p = o->image.p;
    const uint32_t *px = p->px + (size_t)o->image.from_y * (size_t)p->w + (size_t)o->image.from_x;
    size_t next = (size_t)p->w;
    int w = o->image.w, h = o->image.h, flip = o->image.flip, smooth = o->image.smooth, x0 = o->x0, x1 = o->x1;
    double left = o->image.left, top = o->image.top, wide = o->image.wide, high = o->image.high, co = o->image.co, si = o->image.si;
    if (!o->image.turned) {
        // each row is made of two rows of the picture, stretched one time only
        int n = x1 - x0;
        uint32_t little[4096], *room = n > 1024 ? malloc((size_t)n * 16) : little;
        if (!room) out_of_memory();
        uint32_t *row[2] = {room, room + n}, *at = room + 2 * n, *more = room + 3 * n;
        int has[2] = {-1, -1}, same = 1;
        for (int i = 0; i < n; i++) {
            double u = (x0 + i + .5 - left) * w / wide;
            if (flip) u = w - u;
            if (smooth) u -= .5;
            int f = smooth ? (int)((u - floor(u)) * 256) : 0, u0 = (int)floor(u);
            if (u0 < 0 || u0 >= w - 1) f = 0;
            at[i] = (uint32_t)in_range(u0, 0, w - 1);
            more[i] = (uint32_t)f;
            same &= !f;
        }
        for (int j = y0; j < y1; j++) {
            double v = (j + .5 - top) * h / high - (smooth ? .5 : 0);
            uint32_t f = smooth ? (uint32_t)((v - floor(v)) * 256) : 0;
            int need[2] = {in_range((int)floor(v), 0, h - 1), in_range((int)floor(v) + 1, 0, h - 1)};
            if (has[0] != need[0] && has[1] == need[0]) {
                uint32_t *swap = row[0];
                row[0] = row[1], row[1] = swap, has[1] = has[0], has[0] = need[0];
            }
            for (int r = 0; r < 1 + (f > 0); r++) {
                if (has[r] == need[r]) continue;
                has[r] = need[r];
                const uint32_t *from = px + (size_t)need[r] * next;
                if (same)
                    for (int i = 0; i < n; i++) row[r][i] = from[at[i]];
                else
                    for (int i = 0; i < n; i++) row[r][i] = more[i] ? color_mix(from[at[i]], from[at[i] + 1], more[i]) : from[at[i]];
            }
            uint32_t *to = game_at(x0, j);
            for (int i = 0; i < n; i++) color_over(&to[i], f ? color_mix(row[0][i], row[1][i], f) : row[0][i]);
        }
        if (room != little) free(room);
        return;
    }
    double mx = left + wide / 2, my = top + high / 2;
    for (int j = y0; j < y1; j++) {
        // the part of this row that is in the picture
        double dy = j + .5 - my, lo = x0, hi = x1;
        for (int k = 0; k < 2; k++) {
            double by = k ? -si : co, a = (k ? dy * co + high / 2 : dy * si + wide / 2) + .5, most = (k ? high : wide) + 1; // 0 < a + dx * by < most
            if (fabs(by) < 1e-6) continue;
            double e = -a / by, f = (most - a) / by;
            lo = fmin(fmax(lo, mx + fmin(e, f) - 2), x1), hi = fmax(fmin(hi, mx + fmax(e, f) + 2), x0);
        }
        for (int i = (int)lo, end = (int)hi; i < end; i++) {
            // the same point before the turn, from the top left corner
            double dx = i + .5 - mx, a = dx * co + dy * si + wide / 2, b = dy * co - dx * si + high / 2;
            double cover = fmin(fmin(a, wide - a), fmin(b, high - b)) + .5; // soft edges
            if (cover <= 0) continue;
            double u = a * w / wide, v = b * h / high;
            if (flip) u = w - u;
            uint32_t c;
            if (smooth) {
                u -= .5, v -= .5;
                int u0 = (int)floor(u), v0 = (int)floor(v);
                uint32_t f = (uint32_t)((u - u0) * 256), g = (uint32_t)((v - v0) * 256);
                const uint32_t *r0 = px + (size_t)in_range(v0, 0, h - 1) * next, *r1 = px + (size_t)in_range(v0 + 1, 0, h - 1) * next;
                int c0 = in_range(u0, 0, w - 1), c1 = in_range(u0 + 1, 0, w - 1);
                c = color_mix(color_mix(r0[c0], r0[c1], f), color_mix(r1[c0], r1[c1], f), g);
            } else c = px[(size_t)in_range((int)floor(v), 0, h - 1) * next + (size_t)in_range((int)floor(u), 0, w - 1)];
            color_over(game_at(i, j), cover < 1 ? color_mix(0, c, (uint32_t)(cover * 256)) : c);
        }
    }
}
// (x, y) is the top left corner before the picture is turned around its middle.
static void game_image(Text *file, double x, double y, double scale, double turn, uint8_t flip, uint8_t smooth, int64_t columns, int64_t rows, double part, int line) {
    game_need(line);
    Picture *p = picture_get(file, line);
    if (columns < 1 || rows < 1 || columns > p->w || rows > p->h) fail(line, "this picture can't be cut in %lld columns and %lld rows", (long long)columns, (long long)rows);
    int w = p->w / (int)columns, h = p->h / (int)rows; // the part that is shown
    double which = fmod(floor(part), (double)(columns * rows));
    if (!(which >= 0)) which = which < 0 ? which + (double)(columns * rows) : 0;
    int from_x = (int)((int64_t)which % columns) * w, from_y = (int)((int64_t)which / columns) * h;
    double s = game.scale, k = game_limit(scale) * s;
    if (!(k > 0)) return;
    x = game_limit(x) * s, y = game_limit(y) * s;
    double left = floor(x + .5), top = floor(y + .5), wide = floor(x + w * k + .5) - left, high = floor(y + h * k + .5) - top;
    if (smooth) // a much smaller copy starts from a picture that is already smaller
        for (; k <= .5 && (columns * rows == 1 ? w > 1 && h > 1 : !((from_x | from_y | w | h) & 1)); k *= 2) {
            p = picture_half(p);
            from_x /= 2, from_y /= 2, w = columns * rows == 1 ? p->w : w / 2, h = columns * rows == 1 ? p->h : h / 2;
        }
    if (wide < 1 || high < 1) return;
    turn = fmod(game_limit(turn), 360);
    double angle = turn * 3.141592653589793 / 180, co = cos(angle), si = sin(angle), mx = left + wide / 2, my = top + high / 2;
    double reach_x = (fabs(co) * wide + fabs(si) * high) / 2 + 1, reach_y = (fabs(si) * wide + fabs(co) * high) / 2 + 1;
    Op *o = turn == 0 ? op_new(IMAGE, image_paint, cut_x(left), cut_y(top), cut_x(left + wide), cut_y(top + high), (Paint){0, 255})
                      : op_new(IMAGE, image_paint, cut_x(floor(mx - reach_x)), cut_y(floor(my - reach_y)), cut_x(ceil(mx + reach_x)), cut_y(ceil(my + reach_y)), (Paint){0, 255});
    if (!o) return;
    o->image.p = p, o->image.from_x = from_x, o->image.from_y = from_y, o->image.w = w, o->image.h = h;
    o->image.left = left, o->image.top = top, o->image.wide = wide, o->image.high = high, o->image.co = co, o->image.si = si;
    o->image.turned = turn != 0, o->image.flip = flip, o->image.smooth = smooth;
}

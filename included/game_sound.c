
// ---------------------------------------------------------------- game: sounds
// The program starts and stops voices; another thread, that belongs to the system, asks for the sum
// of all the voices, some thousandths of a second at a time. That thread only reads what is here,
// never the memory of the program.

enum { VOICES = 32, SOUND_RATE = 44100 };
typedef struct Sound {
    char *name;
    int16_t *data; // left, right, left, right...
    size_t n;      // how many pairs
    double rate;
    struct Sound *next;
} Sound;
static Sound *sounds;
typedef struct {
    const Sound *sound; // or a note, when it is NULL
    double at, step, end;
    float loud, wanted; // the volume moves little by little: a jump would click
    int on, music;
} Voice;
static Voice voices[VOICES];

static void sound_mix(float *out, int n) { // the next n pairs. Called by the thread of the system
    memset(out, 0, (size_t)n * 2 * sizeof *out);
    sys_sound_lock(1);
    for (int k = 0; k < VOICES; k++) {
        Voice *v = &voices[k];
        const Sound *s = v->sound;
        for (int i = 0; i < n && v->on; i++) {
            float l, r, more = v->wanted - v->loud;
            if (s) {
                size_t a = (size_t)v->at, b = a + 1 < s->n ? a + 1 : v->music ? 0 : a;
                float f = (float)(v->at - (double)a);
                l = (s->data[a * 2] * (1 - f) + s->data[b * 2] * f) / 32768;
                r = (s->data[a * 2 + 1] * (1 - f) + s->data[b * 2 + 1] * f) / 32768;
            } else {
                double t = v->at / SOUND_RATE, a = sin(6.283185307179586 * v->step * t);
                l = r = (float)((a + a * a * a * .4) * fmin(fmin(t / .005, (v->end - v->at) / SOUND_RATE / .02), 1) * .27);
            }
            v->loud += more > .004f ? .004f : more < -.004f ? -.004f : more;
            out[i * 2] += l * v->loud;
            out[i * 2 + 1] += r * v->loud;
            v->at += s ? v->step : 1;
            if (v->at >= v->end) {
                if (v->music) v->at = fmod(v->at, v->end);
                else v->on = 0;
            }
            if (v->wanted == 0 && v->loud == 0) v->on = 0;
        }
    }
    sys_sound_lock(0);
    for (int i = 0; i < n * 2; i++) // many sounds at once: press them together instead of cutting them
        if (fabsf(out[i]) > .8f) out[i] = copysignf(.8f + .2f * tanhf((fabsf(out[i]) - .8f) * 5), out[i]);
}
static void sound_mix16(int16_t *out, int n) { // the same for the systems that want whole numbers
    float b[512];
    for (; n > 0; n -= 256, out += 512) {
        int now = n < 256 ? n : 256;
        sound_mix(b, now);
        for (int i = 0; i < now * 2; i++) out[i] = (int16_t)(b[i] * 32767);
    }
}
#ifndef __wasm__
static void sound_last(void) { // a program without a window lets its last sounds finish
    if (game.open) return;
    double left = 0;
    sys_sound_lock(1);
    for (int k = 0; k < VOICES; k++)
        if (voices[k].on && !voices[k].music) left = fmax(left, (voices[k].end - voices[k].at) / (voices[k].sound ? voices[k].step * SOUND_RATE : SOUND_RATE));
    sys_sound_lock(0);
    if (left > 0) wait_seconds(left + .15);
}
#endif
static int sound_on(void) {
    static int state; // 1: it works, 2: there is no sound here
    if (!state) {
        state = !getenv("COLIBRI_NO_WINDOW") && sys_sound_start() ? 1 : 2;
#ifndef __wasm__ // a page stays after its program
        if (state == 1) atexit(sound_last);
#endif
    }
    return state == 1;
}
static void voice_start(Voice new) {
    sys_sound_lock(1);
    Voice *v = NULL;
    for (int k = 0; k < VOICES; k++) { // a free one, else the one that is the nearest to its end
        Voice *o = &voices[k];
        if (!o->on) {
            v = o;
            break;
        }
        if (!o->music && (!v || o->at / o->end > v->at / v->end)) v = o;
    }
    if (v) *v = new;
    sys_sound_lock(0);
}

static uint32_t wav_u32(const uint8_t *p) { return p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24; }
static const char *wav_read(const uint8_t *d, size_t size, Sound *s) { // NULL, or what is wrong
    if (size < 12 || memcmp(d, "RIFF", 4) || memcmp(d + 8, "WAVE", 4)) return "save it as WAV";
    int kind = 0, parts = 0, bits = 0;
    for (size_t at = 12; at + 8 <= size;) {
        const uint8_t *b = d + at + 8;
        size_t n = wav_u32(d + at + 4), left = size - at - 8;
        if (n > left) n = left; // some programs write the sound before they know its length
        if (!memcmp(d + at, "fmt ", 4) && n >= 16) {
            kind = b[0] | b[1] << 8, parts = b[2] | b[3] << 8, bits = b[14] | b[15] << 8;
            s->rate = wav_u32(b + 4);
            if (kind == 0xFFFE && n >= 26) kind = b[24] | b[25] << 8;
        } else if (!memcmp(d + at, "data", 4)) {
            if (!(kind == 1 && (bits == 8 || bits == 16 || bits == 24 || bits == 32)) && !(kind == 3 && (bits == 32 || bits == 64))) return "save it as a normal WAV (PCM, 16 bits)";
            if (parts < 1 || !(s->rate >= 1000 && s->rate <= 400000)) return "it is damaged";
            size_t one = (size_t)bits / 8, step = one * (size_t)parts;
            if (!(s->n = n / step)) return "it is empty";
            if (!(s->data = malloc(s->n * 4))) out_of_memory();
            for (size_t i = 0; i < s->n * 2; i++) {
                const uint8_t *p = b + i / 2 * step + (parts > 1 ? i % 2 * one : 0);
                double v;
                if (kind == 1) v = one == 1 ? (p[0] - 128) * 256 : (int16_t)(p[one - 2] | p[one - 1] << 8); // the high bytes come last
                else {
                    float f;
                    if (one == 4) memcpy(&f, p, 4), v = f;
                    else memcpy(&v, p, 8);
                    v = v == v ? fmax(-1, fmin(1, v)) * 32767 : 0;
                }
                s->data[i] = (int16_t)v;
            }
            return NULL;
        }
        at += 8 + n + (n & 1);
    }
    return "it is damaged";
}
static Sound *sound_get(Text *file, int line) { // read once
    for (Sound *s = sounds; s; s = s->next)
        if (strlen(s->name) == (size_t)file->len && !memcmp(s->name, file->data, (size_t)file->len)) return s;
    int shown = (int)(file->len > 200 ? 200 : file->len);
    if (path_kind(file) != 1) fail(line, "the sound \"%.*s\" doesn't exist", shown, file->data);
    Text *t = read_file(file, line);
    Sound new = {0};
    const char *bad = wav_read((const uint8_t *)t->data, (size_t)t->len, &new);
    KEEP(t);
    if (bad) fail(line, "can't use the sound \"%.*s\": %s", shown, file->data, bad);
    Sound *s = malloc(sizeof *s);
    if (!s || !(new.name = calloc((size_t)file->len + 1, 1))) out_of_memory();
    memcpy(new.name, file->data, (size_t)file->len);
    new.next = sounds;
    *s = new;
    return sounds = s;
}
static float sound_volume(double v) { return v > 0 ? (float)fmin(v, 10) : 0; }
static void game_sound(Text *file, double volume, int line) {
    Sound *s = sound_get(file, line);
    float loud = sound_volume(volume);
    if (loud > 0 && sound_on()) voice_start((Voice){.sound = s, .step = s->rate / SOUND_RATE, .end = (double)s->n, .loud = loud, .wanted = loud, .on = 1});
}
static void game_stop_music(int line) {
    (void)line;
    sys_sound_lock(1);
    for (int k = 0; k < VOICES; k++)
        if (voices[k].music) voices[k].wanted = 0;
    sys_sound_lock(0);
}
static void game_music(Text *file, double volume, int line) {
    Sound *s = sound_get(file, line);
    if (!sound_on()) return;
    float loud = fmaxf(sound_volume(volume), 1e-6f); // so quiet that nobody hears it, but it goes on
    int already = 0;
    sys_sound_lock(1);
    for (int k = 0; k < VOICES; k++) {
        Voice *v = &voices[k];
        if (!v->on || !v->music || v->wanted == 0) continue;
        if (v->sound == s) already = 1;
        v->wanted = v->sound == s ? loud : 0;
    }
    sys_sound_lock(0);
    if (!already) voice_start((Voice){.sound = s, .step = s->rate / SOUND_RATE, .end = (double)s->n, .loud = loud, .wanted = loud, .on = 1, .music = 1});
}
static void game_beep(double note, double seconds, double volume, int line) {
    if (!(note >= 20 && note <= 20000)) fail(line, "a note is between 20 and 20000");
    float loud = sound_volume(volume);
    if (!(seconds > 0) || loud == 0 || !sound_on()) return;
    voice_start((Voice){.step = note, .end = fmin(seconds, 10) * SOUND_RATE, .loud = loud, .wanted = loud, .on = 1});
}

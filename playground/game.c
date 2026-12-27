// The drawing, the keys and the sounds of `game` for the page to try Colibri: the same C code as in
// a real program, that the interpreter calls through worker.js. A text goes in `texts` first.
#define TRIES 1
static const char *const languages[][2] = {{"", ""}}; // the interpreter translates the errors
#include "../runtime/colibri.c"
#include "../included/game.c"
#include "../included/game_pictures.c"
#include "../included/game_sound.c"
#include "../included/game_paint.c"
#include "../included/game_system.c"
#include "../included/game_card.c"

static Text texts[2];
static Text *answer; // a text that a function gives
static ListP *list;
static int wrong;

FOR_PAGE(start) void start(void) {
    rt_init(0, NULL, __builtin_frame_address(0));
    root_start = &answer;
    root_words = 1;
}
FOR_PAGE(set_text) char *set_text(int k, size_t n) {
    free((char *)texts[k].data);
    char *d = calloc(n + 1, 1);
    if (!d) out_of_memory();
    texts[k] = (Text){(int64_t)n, -1, d, NULL};
    return d;
}
FOR_PAGE(set_pixels) int64_t *set_pixels(size_t n) { // the list that the next function takes
    static ListI pixels;
    if ((size_t)pixels.cap < n) {
        free(pixels.data);
        if (!(pixels.data = malloc(n * sizeof *pixels.data))) out_of_memory();
        pixels.cap = (int64_t)n;
    }
    pixels.len = (int64_t)n;
    list = (ListP *)&pixels;
    return pixels.data;
}
FOR_PAGE(size_of_text) int size_of_text(void) { return (int)answer->len; }
FOR_PAGE(text_of_answer) const char *text_of_answer(void) { return answer->data; }
FOR_PAGE(items) int items(void) { return (int)list->len; }
FOR_PAGE(item) void item(int i) { answer = list->data[i]; }
FOR_PAGE(is_wrong) int is_wrong(void) { return wrong; } // then the answer says what
FOR_PAGE(clean) void clean(void) {
    if (gc_since > gc_limit) gc_collect();
}

#define A (&texts[0])
#define B (&texts[1])
#define CALL(name, params, value)                 \
    FOR_PAGE(do_##name) double do_##name params { \
        Try t = {.prev = NULL};                   \
        double v = 0;                             \
        TRY_SET(t);                               \
        try_top = &t;                             \
        wrong = 0;                                \
        if (!TRY(t.jump)) v = (value);            \
        else {                                    \
            TRY_BACK(t);                          \
            wrong = 1;                            \
            answer = t_new(try_text, strlen(try_text)); \
        }                                         \
        try_top = NULL;                           \
        return v;                                 \
    }
#define DO(name, params, action) CALL(name, params, (action, 0))
DO(open, (double w, double h, double follow), game_open(A, (int64_t)w, (int64_t)h, follow != 0, 0))
CALL(running, (double rest), (waking = pausing, pausing = 0, game_running(rest, 0))) // twice for each image: before and after the wait
DO(close, (void), game_close(0))
DO(full_screen, (double on), game_full_screen(on != 0, 0))
CALL(size, (double wide), game_size(wide != 0, 0))
DO(clip, (double x, double y, double w, double h), game_clip(x, y, w, h, 0))
DO(clear, (void), game_clear(A, 0))
DO(rect, (double x, double y, double w, double h, double round), game_rect(x, y, w, h, A, round, 0))
DO(pixels, (double w, double h), game_pixels((ListI *)list, (int64_t)w, (int64_t)h, 0))
DO(circle, (double x, double y, double r), game_circle(x, y, r, A, 0))
DO(line, (double x, double y, double x2, double y2, double thick), game_line(x, y, x2, y2, A, thick, 0))
DO(text, (double x, double y, double size), game_text(A, x, y, B, size, 0))
CALL(text_width, (double size), game_text_width(A, size, 0))
DO(image, (double x, double y, double scale, double turn, double flip, double smooth, double columns, double rows, double part),
   game_image(A, x, y, scale, turn, flip != 0, smooth != 0, (int64_t)columns, (int64_t)rows, part, 0))
CALL(image_size, (double wide), game_image_size(A, wide != 0, 0))
DO(make_picture, (double w, double h), game_make_picture(A, (ListI *)list, (int64_t)w, (int64_t)h, 0))
DO(triangles, (double light), game_triangles((ListF *)list, A, light != 0, 0))
CALL(has_card, (void), game_has_card(0))
CALL(key, (double how), game_key(A, (int64_t)how, 0))
DO(typed, (void), answer = game_typed(0))
DO(edits, (void), list = game_edits(0))
DO(writing, (void), game_writing(0))
DO(copy, (void), game_copy(A, 0))
DO(paste, (void), answer = game_paste(0))
CALL(mouse, (double wide), game_mouse(wide != 0, 0))
CALL(button, (double now), game_button(A, now != 0, 0))
CALL(wheel, (void), game_wheel(0))
CALL(pad, (double player, double now), game_pad(A, (int64_t)player, now != 0, 0))
CALL(stick, (double player), game_stick(A, (int64_t)player, 0))
CALL(has_pad, (double player), game_has_pad((int64_t)player, 0))
DO(pixel, (double x, double y), answer = game_pixel(x, y, 0))
DO(sound, (double volume), game_sound(A, volume, 0))
DO(music, (double volume), game_music(A, volume, 0))
DO(stop_music, (void), game_stop_music(0))
DO(beep, (double note, double seconds, double volume), game_beep(note, seconds, volume, 0))

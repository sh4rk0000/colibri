// Colibri runtime: memory, text, lists, maps, files.
// It is pasted in front of every compiled program, so everything is `static`
// and the C compiler drops what the program does not use.
// Only `languages` comes before it (see src/language.rs).
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <errno.h>
#include <math.h>
#if !defined __wasm__ || defined TRIES
#include <setjmp.h>
#endif
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <direct.h>
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#include <shellapi.h> // must come after windows.h
#else
#ifdef __APPLE__
#include <dlfcn.h>
#endif
#include <dirent.h>
#ifndef __wasm__
#include <sys/mman.h>
#include <sys/resource.h>
#endif
#include <sys/stat.h>
#include <unistd.h>
#endif

#define likely(x) __builtin_expect(!!(x), 1)
#define unlikely(x) __builtin_expect(!!(x), 0)
#define INLINE static inline __attribute__((always_inline))
#define COLD static __attribute__((noinline, cold))

// A program with a `parallel` has THREADS: each core then has its own memory, its own cleaner
// and its own errors. See the end of this file. Without it, nothing of this costs anything.
#ifdef THREADS
#define TLS _Thread_local
#ifdef __wasm__ // one core, see the end
#define lock(door) ((void)0)
#define unlock(door) ((void)0)
#elif defined _WIN32
typedef SRWLOCK Door;
typedef CONDITION_VARIABLE Bell;
#define DOOR SRWLOCK_INIT
#define BELL CONDITION_VARIABLE_INIT
static void lock(Door *d) { AcquireSRWLockExclusive(d); }
static void unlock(Door *d) { ReleaseSRWLockExclusive(d); }
static void bell_wait(Bell *b, Door *d) { SleepConditionVariableSRW(b, d, INFINITE, 0); }
static void bell_ring(Bell *b) { WakeConditionVariable(b); }
#else
#include <pthread.h>
typedef pthread_mutex_t Door;
typedef pthread_cond_t Bell;
#define DOOR PTHREAD_MUTEX_INITIALIZER
#define BELL PTHREAD_COND_INITIALIZER
static void lock(Door *d) { pthread_mutex_lock(d); }
static void unlock(Door *d) { pthread_mutex_unlock(d); }
static void bell_wait(Bell *b, Door *d) { pthread_cond_wait(b, d); }
static void bell_ring(Bell *b) { pthread_cond_signal(b); }
#endif
#ifndef __wasm__
static Door out_door = DOOR, blocks_door = DOOR;
#endif
#else
#define TLS
#define lock(door) ((void)0)
#define unlock(door) ((void)0)
#endif
#define out_lock() lock(&out_door)
#define out_unlock() unlock(&out_door)

#ifdef __wasm__
// ---------------------------------------------------------------- a web page
// `coli build --web`: the program is inside a page (see src/web.rs and runtime/web.js). Two things are different.
//  - Nothing can wait there: the page must get its turn back. A function that waits writes what it
//    needs in `pause_room` instead of its own stack, and says `pausing`: everybody returns, up to
//    the page. Later the page starts the program again with `waking`: each function goes back to the
//    line where it was. The compiler knows which functions can wait; the others stay as they are.
//  - Nobody can read the local variables of a function. Memory is only cleaned at a POLL, that the
//    compiler puts in the loops, and the pointers needed after it are also in `held`, on the stack.
#define PAGE(name) __attribute__((import_module("page"), import_name(#name)))
#define FOR_PAGE(name) __attribute__((export_name(#name)))
PAGE(wait) void page_wait(double seconds);
PAGE(zone) double page_zone(double time); // seconds between the time here and the one of London
PAGE(ask) int page_ask(int now); // now: with a window of the browser. Gives 0 when nobody can answer
static _Alignas(16) char pause_room[1 << 20];
static char *pause_top = pause_room;
static uint8_t pausing, waking;
static int no_pause, no_clean; // more than 0: C code is in the middle of something
static char *given;            // what the page brings: an answer, a page of the web...
static size_t given_n;
FOR_PAGE(room) char *page_room(size_t n) {
    free(given);
    given = malloc(n + 1);
    given_n = given ? n : 0;
    if (given) given[n] = 0;
    return given;
}
#endif

// ---------------------------------------------------------------- output

static char out_buf[1 << 16];
static size_t out_len;
static int out_tty;
static int out_live; // somebody watches: each line is shown at once

static void raw_write(int fd, const char *p, size_t n) {
    while (n) {
#ifdef _WIN32
        int w = _write(fd, p, n > 16384 ? 16384 : (unsigned)n);
#else
        ssize_t w = write(fd, p, n);
        if (w < 0 && errno == EINTR) continue;
#endif
        if (w <= 0) _exit(1); // the reader is gone, nobody is listening
        p += w;
        n -= (size_t)w;
    }
}
static void out_flush(void) {
    size_t n = out_len;
    out_len = 0;
    raw_write(1, out_buf, n);
}
static void out_bytes(const char *p, size_t n) {
    if (unlikely(n > sizeof out_buf - out_len)) {
        out_flush();
        if (n >= sizeof out_buf) {
            raw_write(1, p, n);
            return;
        }
    }
    memcpy(out_buf + out_len, p, n);
    out_len += n;
}
INLINE void out_char(char c) {
    if (unlikely(out_len == sizeof out_buf)) out_flush();
    out_buf[out_len++] = c;
}
INLINE void out_end(void) {
    if (out_live) out_flush();
}

// ---------------------------------------------------------------- languages
// The messages of this file and of the modules are in English. `languages` has their translations,
// and nothing is looked up before the first error. The same search is explained in src/language.rs.

static void copy_name(char *to, int room, const char *from) {
    int n = 0;
    while (n < room - 1 && from[n]) to[n] = from[n], n++;
    to[n] = 0;
}
// The first language of the settings of the computer, like "fr-FR".
static void system_language(char *name, int room) {
    name[0] = 0;
#ifdef _WIN32
    wchar_t w[85];
    if (LCIDToLocaleName(GetUserDefaultUILanguage(), w, 85, 0)) WideCharToMultiByte(CP_UTF8, 0, w, -1, name, room, NULL, NULL);
#else
    const char *const where[] = {"LC_ALL", "LC_MESSAGES", "LANG"};
#ifdef __APPLE__ // LANG often says only the country
    int n = 2;
#else
    int n = 3;
#endif
    for (int i = 0; i < n; i++) {
        const char *e = getenv(where[i]);
        if (!e || !e[0]) continue;
        copy_name(name, room, e);
        return;
    }
#ifdef __APPLE__
    void *lib = dlopen("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation", RTLD_LAZY);
    if (!lib) return;
    const void *(*all)(void) = (const void *(*)(void))dlsym(lib, "CFLocaleCopyPreferredLanguages");
    long (*count)(const void *) = (long (*)(const void *))dlsym(lib, "CFArrayGetCount");
    const void *(*item)(const void *, long) = (const void *(*)(const void *, long))dlsym(lib, "CFArrayGetValueAtIndex");
    uint8_t (*text)(const void *, char *, long, uint32_t) = (uint8_t (*)(const void *, char *, long, uint32_t))dlsym(lib, "CFStringGetCString");
    const void *list = all && count && item && text ? all() : NULL;
    if (!list || count(list) < 1 || !text(item(list, 0), name, room, 0x08000100)) name[0] = 0;
#endif
#endif
}
static const char *words; // the table of the language of the user, "" for English
static const char *find_words(void) {
    const char *w = __atomic_load_n(&words, __ATOMIC_RELAXED);
    if (w) return w;
    char name[64];
    const char *asked = getenv("COLIBRI_LANG");
    if (asked && asked[0]) copy_name(name, sizeof name, asked);
    else system_language(name, sizeof name);
    size_t n = 0;
    while ((name[n] | 32) >= 'a' && (name[n] | 32) <= 'z') name[n] |= 32, n++;
    name[n] = 0;
    w = "";
    for (size_t i = 0; i < sizeof languages / sizeof *languages; i++)
        if (!strcmp(name, languages[i][0])) w = languages[i][1];
    __atomic_store_n(&words, w, __ATOMIC_RELAXED);
    return w;
}

#define HOLES 8 // a message has fewer holes than that
typedef struct {
    const char *at;
    size_t n;
    char list;
} Hole;
static const char *words_find(const char *w, char list, const char *t, size_t n, Hole *holes, int *score);
// How many letters of the text are those of this message, or -1.
static int words_fit(const char *w, const char *key, const char *t, size_t n, Hole *h) {
    const char *end = t + n;
    size_t k = strcspn(key, "\1");
    if (k > n || memcmp(key, t, k)) return -1;
    int score = (int)k;
    t += k;
    key += k;
    if (!*key) return t == end ? score : -1;
    for (; *key; h++) { // a hole, then k letters
        h->list = key[1];
        h->at = t;
        key += 2;
        k = strcspn(key, "\1");
        if ((size_t)(end - t) < k) return -1;
        if (!key[k]) t = end - k; // the last letters are at the end
        else while ((size_t)(end - t) > k && memcmp(t, key, k)) t++;
        if (memcmp(t, key, k)) return -1;
        h->n = (size_t)(t - h->at);
        Hole inside[HOLES];
        int more = 0;
        if (h->list != '-') words_find(w, h->list, h->at, h->n, inside, &more);
        score += (int)k + more;
        t += k;
        key += k;
    }
    return score;
}
// The best translation in one list, and what goes in its holes.
static const char *words_find(const char *w, char list, const char *t, size_t n, Hole *holes, int *score) {
    const char *best = NULL;
    *score = 0;
    for (const char *p = w; *p; p += (unsigned char)p[1] + 200 * (unsigned char)p[2]) {
        const char *key = p + 3;
        if (*p != list || (*key != 1 && (!n || *key != *t))) continue; // nearly all of them
        Hole h[HOLES];
        int s = words_fit(w, key, t, n, h);
        if (s > *score) {
            *score = s;
            best = key + strlen(key) + 1;
            memcpy(holes, h, sizeof h);
        }
    }
    return best;
}
static size_t words_put(const char *w, char list, const char *t, size_t n, char *out, size_t room) {
    Hole h[HOLES];
    int score;
    const char *says = list == '-' ? NULL : words_find(w, list, t, n, h, &score);
    size_t len = 0;
    if (!says) {
        len = n < room ? n : room;
        memcpy(out, t, len);
        return len;
    }
    for (; *says && len < room; says++) {
        if (*says != 1) {
            out[len++] = *says;
            continue;
        }
        Hole *x = &h[*++says - '0'];
        len += words_put(w, x->list, x->at, x->n, out + len, room - len);
    }
    return len;
}
// '.' is a message, '!' what goes around it.
static void translate(char list, char *text, size_t size) {
    const char *w = find_words();
    if (!*w) return;
    char out[2100];
    size_t n = words_put(w, list, text, strlen(text), out, size - 1 < sizeof out ? size - 1 : sizeof out);
    if (n == size - 1) while (n && out[n - 1] & 0x80) n--; // not half a letter
    memcpy(text, out, n);
    text[n] = 0;
}

// A program started with a double click on Windows owns its window: keep it open to read it.
static void before_exit(void) {
    out_flush();
#ifdef _WIN32
    DWORD list[2];
    if (out_tty && GetConsoleProcessList(list, 2) == 1) {
        char say[100] = "Press Enter to close.";
        translate('!', say, sizeof say);
        raw_write(1, "\n", 1);
        raw_write(1, say, strlen(say));
        int c;
        while ((c = getchar()) != EOF && c != '\n') {}
    }
#endif
}

// try / catch: `fail` jumps back to the nearest try
typedef struct Try {
#if !defined __wasm__ || defined TRIES
    jmp_buf jump;
#endif
#ifdef __wasm__
    char *top;
    int no_pause, no_clean;
#endif
    struct Try *prev;
} Try;
static TLS Try *try_top;
static TLS char try_text[1024];
static TLS int try_line;
#ifdef _WIN32
#define TRY(b) _setjmp(b, NULL) // NULL: jump straight back, without Windows unwinding
#elif defined __wasm__
#ifdef TRIES
__asm__(".globl __c_longjmp\n.tagtype __c_longjmp i32\n__c_longjmp:\n"); // the kind of exception that longjmp throws
#define TRY(b) setjmp(b)
#endif
#define TRY_SET(y) (y.top = pause_top, y.no_pause = no_pause, y.no_clean = no_clean)
#define TRY_BACK(y) (pause_top = y.top, no_pause = y.no_pause, no_clean = y.no_clean)
#else
#define TRY(b) _setjmp(b)
#define longjmp _longjmp
#endif
static const char *const *file_names;
static void (*show_error)(const char *); // for a program with a window and no terminal
static TLS int at_line; // the last call from the program to a file that comes with Colibri (those have no name here)

// `msg` is already in the language of the user, or is a text of the program: it stays like it is.
COLD _Noreturn void fail_with(int line, const char msg[1024]) {
    if (file_names && !file_names[line >> 20]) line = at_line;
    if (try_top) {
        snprintf(try_text, sizeof try_text, "%s", msg);
        try_line = line;
#if !defined __wasm__ || defined TRIES
        longjmp(try_top->jump, 1);
#endif
    }
    out_flush();
    char all[2100];
    int file = line >> 20, n;
    line &= (1 << 20) - 1;
    if (!line) snprintf(all, sizeof all, "Error: %s", msg);
    else if (!file) snprintf(all, sizeof all, "Error on line %d: %s", line, msg);
    else snprintf(all, sizeof all, "Error in %.900s, line %d: %s", file_names[file], line, msg);
    translate('!', all, sizeof all - 1);
    n = (int)strlen(all);
    memcpy(all + n++, "\n", 2);
    if (show_error) show_error(all);
    else raw_write(2, all, (size_t)n);
    before_exit();
    exit(1);
}
COLD _Noreturn void fail(int line, const char *fmt, ...) {
    char msg[1024];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(msg, sizeof msg, fmt, ap);
    va_end(ap);
    translate('.', msg, sizeof msg);
    fail_with(line, msg);
}

// ---------------------------------------------------------------- memory
// A small mark-and-sweep garbage collector.
//  - memory is cut in 64 KB blocks, each block holds cells of one size
//  - a free cell is a 0 bit in `alloc`, so sweeping is just copying bits
//  - the stack is scanned conservatively: compiled code needs no bookkeeping
//  - "atomic" cells hold no pointers and are never scanned

typedef uintptr_t __attribute__((may_alias)) Word;
#define BLOCK ((size_t)65536)
#define SMALL_MAX 8192
#define CLASSES 32
#define CHUNK_BLOCKS 64
#define ONE_MAX ((int64_t)1 << (sizeof(size_t) == 8 ? 46 : 30)) // bytes: more would not even fit in a size_t
#define LIST_MAX (ONE_MAX >> (sizeof(size_t) == 8 ? 4 : 3))       // items

typedef struct Block {
    struct Block *next;
    size_t size;     // cell size, or the whole usable size for a large cell
    size_t total;    // bytes taken from the system (large only)
    uint64_t inverse; // 2^32 / size, to divide with a multiplication
    uint32_t cells, groups;
    uint8_t large, atomic;
    uint64_t alloc[64], mark[64];
} Block;
#define HEADER ((sizeof(Block) + 15) & ~(size_t)15)

typedef struct {
    uint64_t mask; // free cells left in the current group of 64
    char *base;
    size_t size;
    Block *cur, *head, *tail;
    int32_t group;
} Bin;

static TLS Bin bins[2][CLASSES];
static TLS Block *larges;
static Block *free_blocks; // for every core, behind blocks_door
#ifdef THREADS
static TLS Block ***pages; // each core only knows its own blocks
#else
static Block **pages[65536]; // address >> 32, then address >> 16
#endif
#ifdef __wasm__
#define PAGE_TOP(a) 0 // 32 bits
#else
#define PAGE_TOP(a) ((a) >> 32)
#endif
static TLS size_t gc_since, gc_limit;
static TLS char *stack_base, *stack_limit;
static TLS void *root_start;
static TLS size_t root_words;
typedef struct {
    Word *p;
    size_t words;
} Todo;
static TLS Todo *mark_stack;
static TLS size_t mark_len, mark_cap;

// `coli speed` puts runtime/speed.c here
#ifndef SPEED
#define SPEED_MEMORY(n) ((void)0)
#define SPEED_DOING(what, size) ((void)0)
#define SPEED_IMAGE(starts) ((void)0)
#define SPEED_GIVE() ((void)0) // the next SPEED_HELP, on other threads, are for this line
#define SPEED_HELP() ((void)0)
#endif

COLD _Noreturn void out_of_memory(void) {
    try_top = NULL; // nothing can be saved
    fail(0, "the computer has no more memory for this program");
}

static void *os_alloc(size_t n) { // n is a multiple of BLOCK, result is aligned on BLOCK
#ifdef _WIN32
    void *p = VirtualAlloc(NULL, n, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    if (!p) out_of_memory();
    return p;
#elif defined __wasm__
    void *p = aligned_alloc(BLOCK, n);
    if (!p) out_of_memory();
    return p;
#else
    char *p = mmap(NULL, n + BLOCK, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p == MAP_FAILED) out_of_memory();
    size_t skip = (BLOCK - ((uintptr_t)p & (BLOCK - 1))) & (BLOCK - 1);
    if (skip) munmap(p, skip);
    if (BLOCK - skip) munmap(p + skip + n, BLOCK - skip);
    return p + skip;
#endif
}
static void os_free(void *p, size_t n) {
#ifdef _WIN32
    (void)n;
    VirtualFree(p, 0, MEM_RELEASE);
#elif defined __wasm__
    (void)n;
    free(p);
#else
    munmap(p, n);
#endif
}

static void page_set(void *start, size_t n, Block *b) {
    for (uintptr_t a = (uintptr_t)start; n; a += BLOCK, n -= BLOCK) {
        Block ***top = &pages[PAGE_TOP(a) & 0xffff];
        if (!*top && !(*top = calloc(65536, sizeof(Block *)))) out_of_memory();
        (*top)[(a >> 16) & 0xffff] = b;
    }
}
INLINE Block *page_get(uintptr_t a) {
    if (PAGE_TOP(a) >> 16) return NULL;
    Block **t = pages[PAGE_TOP(a)];
    return t ? t[(a >> 16) & 0xffff] : NULL;
}

static Block *block_new(void) {
    lock(&blocks_door);
    if (!free_blocks) {
        char *p = os_alloc(CHUNK_BLOCKS * BLOCK);
        for (int i = CHUNK_BLOCKS - 1; i >= 0; i--) {
            Block *b = (Block *)(p + (size_t)i * BLOCK);
            b->next = free_blocks;
            free_blocks = b;
        }
    }
    Block *b = free_blocks;
    free_blocks = b->next;
    unlock(&blocks_door);
    memset(b, 0, sizeof *b);
    return b;
}
static void block_release(Block *b) {
    page_set(b, BLOCK, NULL);
    lock(&blocks_door);
    b->next = free_blocks;
    free_blocks = b;
    unlock(&blocks_door);
}

INLINE int size_class(size_t n) {
    if (n <= 128) return n ? (int)((n - 1) >> 4) : 0;
    int lg = 63 - __builtin_clzll((unsigned long long)(n - 1));
    return (lg - 7) * 4 + 8 + (int)(((n - 1) >> (lg - 2)) & 3);
}
static size_t class_size(int c) {
    if (c < 8) return (size_t)(c + 1) * 16;
    int lg = (c - 8) / 4 + 7, sub = (c - 8) % 4;
    return ((size_t)1 << lg) + ((size_t)(sub + 1) << (lg - 2));
}
INLINE uint64_t group_valid(Block *b, uint32_t g) {
    uint32_t left = b->cells - g * 64;
    return left >= 64 ? ~0ull : (1ull << left) - 1;
}

INLINE void mark_word(uintptr_t a) {
    Block *b = page_get(a);
    if (!b) return;
    uintptr_t start = (uintptr_t)b + HEADER;
    if (a < start) return;
    size_t i = 0;
    if (b->large) {
        if (a - start >= b->size) return;
    } else {
        i = (size_t)(((a - start) * b->inverse) >> 32);
        if (i >= b->cells) return;
    }
    uint64_t bit = 1ull << (i & 63);
    if (!(b->alloc[i >> 6] & bit) || (b->mark[i >> 6] & bit)) return;
    b->mark[i >> 6] |= bit;
    if (b->atomic) return;
    if (unlikely(mark_len == mark_cap)) {
        mark_cap = mark_cap ? mark_cap * 2 : 4096;
        mark_stack = realloc(mark_stack, mark_cap * sizeof(Todo));
        if (!mark_stack) out_of_memory();
    }
    Word *p = (Word *)(start + i * b->size);
    __builtin_prefetch(p);
    mark_stack[mark_len++] = (Todo){p, b->size / sizeof(Word)};
}
__attribute__((no_sanitize("address"))) // it reads the whole stack, also between the variables
static void mark_range(void *from, size_t words) {
    Word *p = from;
    for (size_t i = 0; i < words; i++) mark_word(p[i]);
}
static __attribute__((noinline)) void mark_all(void) {
    char *sp = (char *)((uintptr_t)__builtin_frame_address(0) & ~(uintptr_t)7);
    mark_range(root_start, root_words);
    mark_range(sp, (size_t)(stack_base - sp) / sizeof(Word));
#ifdef __wasm__
    mark_range(pause_room, (size_t)(pause_top - pause_room) / sizeof(Word));
#endif
    // a short queue gives the prefetched memory time to arrive
    Todo queue[16] = {{0}};
    for (unsigned i = 0, idle = 0; idle < 16; i = (i + 1) & 15) {
        Todo t = queue[i];
        if (mark_len) {
            queue[i] = mark_stack[--mark_len];
            __builtin_prefetch(queue[i].p);
        } else queue[i].words = 0;
        idle = t.words || queue[i].words ? 0 : idle + 1;
        mark_range(t.p, t.words);
    }
}
static __attribute__((noinline)) void gc_collect(void) {
    SPEED_DOING(SPEED_CLEANING, SPEED_LONG);
    for (int a = 0; a < 2; a++)
        for (int c = 0; c < CLASSES; c++) {
            Bin *b = &bins[a][c];
            if (b->mask) b->cur->alloc[b->group] &= ~b->mask;
            b->mask = 0;
        }
#ifndef __wasm__
    __builtin_unwind_init(); // push every register on the stack
#endif
    void (*volatile mark)(void) = mark_all;
    mark();
    size_t live = 0;
    for (int a = 0; a < 2; a++)
        for (int c = 0; c < CLASSES; c++) {
            Bin *b = &bins[a][c];
            Block **link = &b->head, *k;
            b->tail = NULL;
            while ((k = *link)) {
                size_t n = 0;
                for (uint32_t g = 0; g < k->groups; g++) {
#ifdef GC_TORTURE // fill what is freed with garbage, so that a mistake shows at once
                    for (uint64_t dead = k->alloc[g] & ~k->mark[g]; dead; dead &= dead - 1)
                        memset((char *)k + HEADER + (g * 64 + (size_t)__builtin_ctzll(dead)) * k->size, 0xDD, k->size);
#endif
                    k->alloc[g] = k->mark[g];
                    k->mark[g] = 0;
                    n += (size_t)__builtin_popcountll(k->alloc[g]);
                }
                if (n) {
                    live += n * k->size;
                    b->tail = k;
                    link = &k->next;
                } else {
                    *link = k->next;
                    block_release(k);
                }
            }
            b->cur = b->head;
            b->group = -1;
        }
    Block **link = &larges, *k;
    while ((k = *link)) {
        if (k->mark[0]) {
            k->mark[0] = 0;
            live += k->size;
            link = &k->next;
        } else {
            *link = k->next;
            if (k->total == BLOCK) block_release(k);
            else {
                page_set(k, k->total, NULL);
                os_free(k, k->total);
            }
        }
    }
    gc_since = 0;
    // Clean again after 4 times what is alive, but between 32 and 128 MB,
    // or after as much as what is alive for the big programs.
    gc_limit = live * 4;
    if (gc_limit < (size_t)32 << 20) gc_limit = (size_t)32 << 20;
    if (gc_limit > (size_t)128 << 20) gc_limit = (size_t)128 << 20;
    if (gc_limit < live) gc_limit = live;
}

static __attribute__((noinline)) void *gc_refill(Bin *b, int atomic) {
    for (;;) {
        while (b->cur) {
            while (++b->group < (int32_t)b->cur->groups) {
                uint32_t g = (uint32_t)b->group;
                uint64_t valid = group_valid(b->cur, g), m = ~b->cur->alloc[g] & valid;
                if (!m) continue;
                b->cur->alloc[g] = valid;
                b->base = (char *)b->cur + HEADER + (size_t)g * 64 * b->size;
                gc_since += (size_t)__builtin_popcountll(m) * b->size;
                int i = __builtin_ctzll(m);
                b->mask = m & (m - 1);
                return b->base + (size_t)i * b->size;
            }
            if (!b->cur->next) break;
            b->cur = b->cur->next;
            b->group = -1;
        }
#ifndef __wasm__
        if (gc_since > gc_limit) {
            gc_collect();
            if (b->cur) continue;
        }
#endif
        Block *k = block_new();
        k->size = b->size;
        k->inverse = ((1ull << 32) + b->size - 1) / b->size;
        k->cells = (uint32_t)((BLOCK - HEADER) / b->size);
        k->groups = (k->cells + 63) / 64;
        k->atomic = (uint8_t)atomic;
        page_set(k, BLOCK, k);
        if (b->tail) b->tail->next = k;
        else b->head = k;
        b->tail = b->cur = k;
        b->group = -1;
    }
}
static __attribute__((noinline)) void *gc_large(size_t n, int atomic) {
    if (n > (size_t)ONE_MAX * 2 + 64) out_of_memory(); // a growing text takes twice its size
#ifndef __wasm__
    if (gc_since > gc_limit) gc_collect();
#endif
    size_t total = (n + HEADER + BLOCK - 1) & ~(BLOCK - 1);
    Block *k;
    if (total == BLOCK) k = block_new();
    else {
        k = os_alloc(total);
        memset(k, 0, sizeof *k);
    }
    k->size = n & ~(size_t)7;
    if (k->size < n) k->size += 8;
    k->total = total;
    k->large = 1;
    k->atomic = (uint8_t)atomic;
    k->cells = k->groups = 1;
    k->alloc[0] = 1;
    k->next = larges;
    larges = k;
    page_set(k, total, k);
    gc_since += total;
    return (char *)k + HEADER;
}
INLINE void *gc_alloc(size_t n, int atomic) {
    SPEED_MEMORY(n);
#if defined GC_TORTURE && !defined __wasm__
    static TLS int turn;
    if (++turn % GC_TORTURE == 0) gc_collect();
#endif
    if (likely(n <= SMALL_MAX)) {
        Bin *b = &bins[atomic][size_class(n)];
        if (likely(b->mask)) {
            int i = __builtin_ctzll(b->mask);
            b->mask &= b->mask - 1;
            return b->base + (size_t)i * b->size;
        }
        return gc_refill(b, atomic);
    }
    return gc_large(n, atomic);
}
static void memory_empty(void) {
    memset(bins, 0, sizeof bins);
    for (int a = 0; a < 2; a++)
        for (int c = 0; c < CLASSES; c++) {
            bins[a][c].size = class_size(c);
            bins[a][c].group = -1;
        }
    larges = NULL;
    gc_since = 0;
    gc_limit = (size_t)32 << 20;
}
static void gc_init(void) {
#ifdef THREADS
    if (!(pages = calloc(65536, sizeof *pages))) out_of_memory();
#endif
    memory_empty();
}

#ifdef __wasm__
#ifdef GC_TORTURE
#define POLL() if (!no_clean) gc_collect()
#else
#define POLL() if (unlikely(gc_since > gc_limit) && !no_clean) gc_collect()
#endif
// `deep` stands for the stack of the browser, that nobody can measure.
#define STACK_CHECK(line, room)                                                   \
    volatile char deep[room];                                                     \
    deep[0] = 0;                                                                  \
    if (unlikely((char *)deep < stack_limit)) fail(line, "a function calls itself too many times without stopping")
INLINE void *pause_frame(size_t n, int line) {
    char *f = pause_top;
    n = (n + 15) & ~(size_t)15;
    if (unlikely(n > (size_t)(pause_room + sizeof pause_room - f))) fail(line, "a function calls itself too many times without stopping");
    pause_top = f + n;
    return f;
}
#else
#define STACK_CHECK(line)                                                         \
    if (unlikely((char *)__builtin_frame_address(0) < stack_limit))               \
    fail(line, "a function calls itself too many times without stopping")
#endif

// A loop on several cores can read everything, but only change what it made itself.
#ifdef THREADS
static TLS uint8_t in_parallel;
COLD _Noreturn void fail_own(int line) { fail(line, "a `parallel` can't change something that was made outside of it"); }
#define OWN(p, line) if (unlikely(in_parallel && !page_get((uintptr_t)(p)))) fail_own(line)
#define MINE(p) (!in_parallel || page_get((uintptr_t)(p)))
#else
#define OWN(p, line) ((void)0)
#define MINE(p) 1
#endif

// keeps an object alive for the collector until this point
#define KEEP(p) __asm__ volatile("" : : "r"(p))

// ---------------------------------------------------------------- numbers

COLD _Noreturn void fail_big(int line) { fail(line, "this whole number is too big (the limit is about 9 billion billion)"); }
COLD _Noreturn void fail_zero(int line) { fail(line, "can't divide by zero"); }

INLINE int64_t i_add(int64_t a, int64_t b, int line) {
    long long r;
    if (unlikely(__builtin_add_overflow(a, b, &r))) fail_big(line);
    return r;
}
INLINE int64_t i_sub(int64_t a, int64_t b, int line) {
    long long r;
    if (unlikely(__builtin_sub_overflow(a, b, &r))) fail_big(line);
    return r;
}
INLINE int64_t i_mul(int64_t a, int64_t b, int line) {
    long long r;
#ifdef __wasm__ // no instruction there tells that a product is too big: the small ones first
    if (likely((uint64_t)a + 0x80000000u < 0x100000000ull && (uint64_t)b + 0x80000000u < 0x100000000ull)) return a * b;
#endif
    if (unlikely(__builtin_mul_overflow(a, b, &r))) fail_big(line);
    return r;
}
INLINE int64_t i_div(int64_t a, int64_t b, int line) {
    if (unlikely(b == 0)) fail_zero(line);
    if (unlikely(b == -1)) return i_sub(0, a, line);
    int64_t q = a / b;
    return q - ((a % b != 0) & ((a < 0) != (b < 0)));
}
INLINE int64_t i_mod(int64_t a, int64_t b, int line) {
    if (unlikely(b == 0)) fail_zero(line);
    if (unlikely(b == -1)) return 0;
    int64_t r = a % b;
    return r + ((r != 0 && (r < 0) != (b < 0)) ? b : 0);
}
// when nothing is negative
INLINE int64_t i_div_up(int64_t a, int64_t b, int line) {
    if (unlikely(b == 0)) fail_zero(line);
    return (int64_t)((uint64_t)a / (uint64_t)b);
}
INLINE int64_t i_mod_up(int64_t a, int64_t b, int line) {
    if (unlikely(b == 0)) fail_zero(line);
    return (int64_t)((uint64_t)a % (uint64_t)b);
}
static int64_t i_pow(int64_t a, int64_t n, int line) {
    if (n < 0) fail(line, "a whole number can't have a negative power; write it with a decimal, like 2.0 ** -1");
    int64_t r = 1;
    for (;;) {
        if (n & 1) r = i_mul(r, a, line);
        n >>= 1;
        if (!n) return r;
        a = i_mul(a, a, line);
    }
}
INLINE double f_div(double a, double b, int line) {
    if (unlikely(b == 0)) fail_zero(line);
    return a / b;
}
INLINE double f_idiv(double a, double b, int line) { return floor(f_div(a, b, line)); }
INLINE double f_mod(double a, double b, int line) {
    if (unlikely(b == 0)) fail_zero(line);
    if (likely(fabs(a) < 0x1p53 && fabs(b) < 0x1p53)) { // whole numbers: much faster
        int64_t x = (int64_t)a, y = (int64_t)b;
        if ((double)x == a && (double)y == b) {
            int64_t r = x % y;
            return r ? (double)(r + ((r < 0) != (y < 0) ? y : 0)) : copysign(0, a);
        }
    }
    double r = fmod(a, b);
    return (r != 0 && (r < 0) != (b < 0)) ? r + b : r;
}
static int64_t f_whole(double d, int line);
INLINE int64_t f_to_int(double d, int line) { // for round/floor/ceil
    if (unlikely(!(d >= -9223372036854775808.0 && d < 9223372036854775808.0))) fail_big(line);
    return (int64_t)d;
}
static double f_round_to(double d, int64_t digits) {
    if (digits > 15 || digits < -300 || !isfinite(d)) return d;
    char b[400];
    if (digits >= 0) {
        // nudge so that 2.675 rounds to 2.68, like people expect
        snprintf(b, sizeof b, "%.*f", (int)digits, d + copysign(fabs(d) * 1e-15, d));
        return strtod(b, NULL);
    }
    double p = pow(10, (double)-digits);
    return round(d / p) * p;
}
INLINE double f_sqrt(double d, int line) {
    if (unlikely(d < 0)) fail(line, "can't take the square root of a negative number");
    return sqrt(d);
}
static double f_log(double d, int line) {
    if (d <= 0) fail(line, "log needs a number above zero");
    return log(d);
}
static size_t fmt_int(char *b, int64_t v) {
    char t[24];
    size_t n = 0, k = 0;
    uint64_t u = v < 0 ? 0 - (uint64_t)v : (uint64_t)v;
    do t[n++] = (char)('0' + u % 10);
    while (u /= 10);
    if (v < 0) b[k++] = '-';
    while (n) b[k++] = t[--n];
    return k;
}
static size_t fmt_dec(char *b, double d) { // b needs 40 bytes
    if (d != d) return (size_t)sprintf(b, "not a number");
    if (isinf(d)) return (size_t)sprintf(b, d < 0 ? "-infinity" : "infinity");
    if (d == floor(d) && fabs(d) < 1e15) return fmt_int(b, (int64_t)d);
    return (size_t)snprintf(b, 40, "%.15g", d);
}
static __attribute__((noinline)) int64_t f_whole(double d, int line) {
    if (d >= -9223372036854775808.0 && d < 9223372036854775808.0 && (double)(int64_t)d == d) return (int64_t)d;
    char b[40];
    b[fmt_dec(b, d)] = 0;
    fail(line, "a whole number is needed here, but this is %s (you can use round)", b);
}

INLINE int64_t to_whole(double d, int line) {
    if (likely(d > -9e18 && d < 9e18 && (double)(int64_t)d == d)) return (int64_t)d;
    return f_whole(d, line);
}

// ---------------------------------------------------------------- text

typedef struct {
    int64_t used, cap;
    char data[];
} Buf;
typedef struct Text {
    int64_t len;   // bytes
    int64_t chars; // letters, -1 when not counted yet
    const char *data;
    Buf *buf; // growing buffer shared by long texts, so s = s + x stays fast
} Text;

static Text t_empty = {0, 0, "", NULL};
static Text t_true = {4, 4, "true", NULL}, t_false = {5, 5, "false", NULL};
static Text t_ascii[128];
static char t_ascii_data[128];

INLINE Text *t_alloc(int64_t len, char **data) {
    if (sizeof(size_t) < 8 && unlikely(len > ONE_MAX)) out_of_memory();
    Text *t = gc_alloc(sizeof(Text) + (size_t)len, 1);
    t->len = len;
    t->chars = -1;
    t->data = (char *)(t + 1);
    t->buf = NULL;
    *data = (char *)(t + 1);
    return t;
}
static Text *t_new(const char *p, size_t n) {
    if (!n) return &t_empty;
    if (n == 1 && (unsigned char)*p < 128) return &t_ascii[(unsigned char)*p];
    char *d;
    Text *t = t_alloc((int64_t)n, &d);
    memcpy(d, p, n);
    return t;
}
static __attribute__((noinline)) int64_t t_count(Text *t) {
    int64_t n = 0;
    for (int64_t i = 0; i < t->len; i++) n += (t->data[i] & 0xC0) != 0x80;
    __atomic_store_n(&t->chars, n, __ATOMIC_RELAXED); // two cores may count the same text: same result
    return n;
}
INLINE int64_t t_len(Text *t) {
#ifdef THREADS
    int64_t n = __atomic_load_n(&t->chars, __ATOMIC_RELAXED);
#else
    int64_t n = t->chars;
#endif
    return n >= 0 ? n : t_count(t);
}
static Text *t_concat(Text *a, Text *b) {
    if (!a->len) return b;
    if (!b->len) return a;
    int64_t n = a->len + b->len;
    int64_t chars = a->chars >= 0 && b->chars >= 0 ? a->chars + b->chars : -1;
    if (n < 256) {
        char *d;
        Text *t = t_alloc(n, &d);
        memcpy(d, a->data, (size_t)a->len);
        memcpy(d + a->len, b->data, (size_t)b->len);
        t->chars = chars;
        return t;
    }
    if (unlikely(n > ONE_MAX)) out_of_memory();
    Buf *buf = a->buf;
    if (!(buf && MINE(buf) && a->data + a->len == buf->data + buf->used && buf->used + b->len <= buf->cap)) {
        SPEED_DOING(SPEED_COPY, a->len);
        buf = gc_alloc(sizeof(Buf) + (size_t)n * 2, 1);
        buf->cap = n * 2;
        buf->used = a->len;
        memcpy(buf->data, a->data, (size_t)a->len);
        Text *t = gc_alloc(sizeof(Text), 0);
        memcpy(buf->data + buf->used, b->data, (size_t)b->len);
        buf->used += b->len;
        *t = (Text){n, chars, buf->data, buf};
        return t;
    }
    Text *t = gc_alloc(sizeof(Text), 0);
    memcpy(buf->data + buf->used, b->data, (size_t)b->len);
    buf->used += b->len;
    *t = (Text){n, chars, a->data, buf};
    return t;
}
static Text *t_build(int n, Text **parts) {
    int64_t len = 0;
    for (int i = 0; i < n; i++) len += parts[i]->len;
    if (!len) return &t_empty;
    char *d;
    Text *t = t_alloc(len, &d);
    for (int i = 0; i < n; i++) {
        memcpy(d, parts[i]->data, (size_t)parts[i]->len);
        d += parts[i]->len;
    }
    return t;
}
static Text *t_from_int(int64_t v) {
    char b[24];
    return t_new(b, fmt_int(b, v));
}
static Text *t_from_dec(double v) {
    char b[40];
    return t_new(b, fmt_dec(b, v));
}
INLINE Text *t_from_bool(uint8_t v) { return v ? &t_true : &t_false; }
INLINE uint8_t t_eq(Text *a, Text *b) { return a == b || (a->len == b->len && !memcmp(a->data, b->data, (size_t)a->len)); }
static int t_cmp(Text *a, Text *b) {
    int c = memcmp(a->data, b->data, (size_t)(a->len < b->len ? a->len : b->len));
    return c ? c : (a->len > b->len) - (a->len < b->len);
}
// the same with a text of the program: the C compiler knows its size
INLINE uint8_t t_is(Text *a, const char *b, int64_t n) { return a->len == n && !memcmp(a->data, b, (size_t)n); }
INLINE int t_cmp_letter(Text *a, int b) { // b is one byte
    if (!a->len) return -1;
    int c = (unsigned char)a->data[0] - b;
    return c ? c : a->len > 1;
}
// position in bytes of letter number i (0 <= i <= letters)
static int64_t t_offset(Text *t, int64_t i) {
    if (t_len(t) == t->len) return i;
    int64_t p = 0;
    while (i > 0 && p < t->len) {
        p++;
        while (p < t->len && (t->data[p] & 0xC0) == 0x80) p++;
        i--;
    }
    return p;
}
static __attribute__((noinline)) int64_t index_slow(int64_t i, int64_t len, int line, const char *what, const char *item) {
    if (i < 0 && i >= -len) return i + len;
    if (!len) fail(line, "this %s is empty, so there is no %s number %lld", what, item, (long long)i);
    fail(line, "there is no %s number %lld: this %s has %lld (numbers go from 0 to %lld)", item, (long long)i, what,
         (long long)len, (long long)len - 1);
}
static __attribute__((noinline)) Text *t_at_slow(Text *t, int64_t i, int line) {
    int64_t n = t_len(t);
    if (unlikely((uint64_t)i >= (uint64_t)n)) i = index_slow(i, n, line, "text", "letter");
    if (n == t->len) return &t_ascii[(unsigned char)t->data[i] & 127];
    int64_t p = t_offset(t, i), e = p + 1;
    while (e < t->len && (t->data[e] & 0xC0) == 0x80) e++;
    return t_new(t->data + p, (size_t)(e - p));
}
INLINE Text *t_at(Text *t, int64_t i, int line) {
    int64_t n = t_len(t);
    if (likely((uint64_t)i < (uint64_t)n && n == t->len)) return &t_ascii[(unsigned char)t->data[i] & 127];
    return t_at_slow(t, i, line);
}
INLINE int t_at_cmp(Text *t, int64_t i, int b, int line) { // t[i] compared with one byte
    int64_t n = t_len(t);
    if (likely((uint64_t)i < (uint64_t)n && n == t->len)) return (unsigned char)t->data[i] - b;
    return t_cmp_letter(t_at_slow(t, i, line), b);
}
static __attribute__((noinline)) Text *t_next_long(Text *t, int64_t *pos) {
    int64_t p = *pos, e = p + 1;
    while (e < t->len && (t->data[e] & 0xC0) == 0x80) e++;
    *pos = e;
    return t_new(t->data + p, (size_t)(e - p));
}
// next letter for loops; moves *pos
INLINE Text *t_next(Text *t, int64_t *pos) {
    unsigned char c = (unsigned char)t->data[*pos];
    if (unlikely(c >= 128)) return t_next_long(t, pos);
    ++*pos;
    return &t_ascii[c];
}
// turns "a to b" (b included, negatives from the end) into [*a, *b)
static void slice_fix(int64_t *a, int64_t *b, int64_t len) {
    if (*a < 0) *a += len;
    if (*b < 0) *b += len;
    if (*a < 0) *a = 0;
    if (*b >= len) *b = len - 1;
    *b += 1;
    if (*a > *b) *a = *b;
    if (*b < 0) *a = *b = 0;
}
static Text *t_slice(Text *t, int64_t a, int64_t b) {
    slice_fix(&a, &b, t_len(t));
    int64_t p = t_offset(t, a), e = t_offset(t, b);
    return t_new(t->data + p, (size_t)(e - p));
}
static const char *mem_find(const char *h, size_t hn, const char *n, size_t nn) {
    if (!nn) return h;
    if (nn > hn) return NULL;
    const char *end = h + hn - nn + 1;
    while (h < end && (h = memchr(h, n[0], (size_t)(end - h)))) {
        if (!memcmp(h, n, nn)) return h;
        h++;
    }
    return NULL;
}
static uint8_t t_has(Text *t, Text *x) { return mem_find(t->data, (size_t)t->len, x->data, (size_t)x->len) != NULL; }
INLINE uint8_t t_in(Text *x, Text *t, const char *data, int64_t len) { // t is a text of the program: data, len
    return likely(x->len == 1) ? memchr(data, x->data[0], (size_t)len) != NULL : t_has(t, x);
}
static int64_t t_find(Text *t, Text *x) {
    const char *p = mem_find(t->data, (size_t)t->len, x->data, (size_t)x->len);
    if (!p) return -1;
    int64_t n = 0;
    for (const char *q = t->data; q < p; q++) n += (*q & 0xC0) != 0x80;
    return n;
}
static uint8_t t_starts(Text *t, Text *x) { return x->len <= t->len && !memcmp(t->data, x->data, (size_t)x->len); }
static uint8_t t_ends(Text *t, Text *x) { return x->len <= t->len && !memcmp(t->data + t->len - x->len, x->data, (size_t)x->len); }
static Text *t_repeat(Text *t, int64_t n) {
    if (n <= 0 || !t->len) return &t_empty;
    int64_t total;
    if (__builtin_mul_overflow(t->len, n, &total) || total > ONE_MAX) out_of_memory();
    char *d;
    Text *r = t_alloc(total, &d);
    for (int64_t i = 0; i < n; i++) memcpy(d + i * t->len, t->data, (size_t)t->len);
    return r;
}
static Text *t_replace(Text *t, Text *a, Text *b) {
    if (!a->len) return t;
    int64_t hits = 0;
    const char *p = t->data, *end = t->data + t->len, *q;
    while ((q = mem_find(p, (size_t)(end - p), a->data, (size_t)a->len))) hits++, p = q + a->len;
    if (!hits) return t;
    int64_t len = t->len + hits * (b->len - a->len);
    if (!len) return &t_empty;
    char *d;
    Text *r = t_alloc(len, &d);
    p = t->data;
    while ((q = mem_find(p, (size_t)(end - p), a->data, (size_t)a->len))) {
        memcpy(d, p, (size_t)(q - p));
        d += q - p;
        memcpy(d, b->data, (size_t)b->len);
        d += b->len;
        p = q + a->len;
    }
    memcpy(d, p, (size_t)(end - p));
    return r;
}
// a-z plus the accented letters of western Europe
static Text *t_case(Text *t, int up) {
    if (!t->len) return t;
    char *d;
    Text *r = t_alloc(t->len, &d);
    memcpy(d, t->data, (size_t)t->len);
    for (int64_t i = 0; i < t->len; i++) {
        unsigned char c = (unsigned char)d[i];
        if (up ? c >= 'a' && c <= 'z' : c >= 'A' && c <= 'Z') d[i] = (char)(c ^ 32);
        else if (c >= 0xC2 && i + 1 < t->len) {
            unsigned char e = (unsigned char)d[i + 1];
            if (c == 0xC3 && e != 0x97 && e != 0xB7) {
                if (up ? e >= 0xA0 && e <= 0xBE : e >= 0x80 && e <= 0x9E) d[i + 1] = (char)(e ^ 32);
            } else if (c == 0xC5 && (e == 0x92 || e == 0x93)) d[i + 1] = (char)(up ? 0x92 : 0x93);
            i++;
        }
    }
    return r;
}
INLINE int is_space(char c) { return c == ' ' || (c >= '\t' && c <= '\r'); }
static Text *t_trim(Text *t) {
    int64_t a = 0, b = t->len;
    while (a < b && is_space(t->data[a])) a++;
    while (b > a && is_space(t->data[b - 1])) b--;
    return a == 0 && b == t->len ? t : t_new(t->data + a, (size_t)(b - a));
}
static int t_parse(Text *t, double *v) {
    t = t_trim(t);
    if (!t->len || t->len > 300) return 0;
    int digit = 0;
    for (int64_t i = 0; i < t->len; i++) {
        char c = t->data[i];
        if (c >= '0' && c <= '9') digit = 1;
        else if (!strchr("+-.eE", c) || !c) return 0;
    }
    if (!digit) return 0;
    char b[304], *end;
    memcpy(b, t->data, (size_t)t->len);
    b[t->len] = 0;
    *v = strtod(b, &end);
    return *end == 0 && isfinite(*v);
}
static double t_number(Text *t, int line) {
    if (t->len && t->len <= 15) { // only digits, most often
        int64_t n = 0, i = 0;
        for (unsigned d; i < t->len && (d = (unsigned)t->data[i] - '0') < 10; i++) n = n * 10 + d;
        if (i == t->len) return (double)n;
    }
    double v;
    if (!t_parse(t, &v)) fail(line, "\"%.*s\" is not a number (check first with is_number)", (int)(t->len > 60 ? 60 : t->len), t->data);
    return v;
}
static uint8_t t_is_number(Text *t) {
    double v;
    return (uint8_t)t_parse(t, &v);
}

// ---------------------------------------------------------------- random

static TLS uint64_t rng[4];
static uint64_t rng_next(void) { // xoshiro256**
    uint64_t r = rng[1] * 5;
    r = ((r << 7) | (r >> 57)) * 9;
    uint64_t t = rng[1] << 17;
    rng[2] ^= rng[0];
    rng[3] ^= rng[1];
    rng[1] ^= rng[2];
    rng[0] ^= rng[3];
    rng[2] ^= t;
    rng[3] = (rng[3] << 45) | (rng[3] >> 19);
    return r;
}
static uint64_t rng_below(uint64_t n) { // 0 means the full range
    if (!n) return rng_next();
    uint64_t min = (0 - n) % n, r;
    do r = rng_next();
    while (r < min);
    return r % n;
}
static void rng_start(uint64_t seed) {
    for (int i = 0; i < 4; i++) { // splitmix64
        uint64_t z = (seed += 0x9E3779B97F4A7C15ull);
        z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9ull;
        z = (z ^ (z >> 27)) * 0x94D049BB133111EBull;
        rng[i] = z ^ (z >> 31);
    }
}
static double random_dec(void) { return (double)(rng_next() >> 11) * 0x1p-53; }
static int64_t random_int(int64_t a, int64_t b) {
    if (a > b) {
        int64_t t = a;
        a = b;
        b = t;
    }
    return (int64_t)((uint64_t)a + rng_below((uint64_t)b - (uint64_t)a + 1));
}

// ---------------------------------------------------------------- type descriptions (print and ==)

enum { K_INT, K_DEC, K_BOOL, K_TEXT, K_LIST, K_MAP, K_THING, K_FUNC };
typedef struct Type {
    int kind;
    const struct Type *a, *b; // list: item. map: key, value
    const char *name;
    int fields;
    const char *const *names;
    const struct Type *const *types;
    const uint32_t *offsets;
    void *(*fresh)(void); // makes a new one, for a thing
} Type;
static const Type T_INT = {.kind = K_INT}, T_DEC = {.kind = K_DEC}, T_BOOL = {.kind = K_BOOL}, T_TEXT = {.kind = K_TEXT}, T_FUNC = {.kind = K_FUNC};
static uint8_t slot_eq(const void *a, const void *b, const Type *t, int depth);

// A function that is a value. The program knows which one is number f.
typedef struct {
    int64_t f;
    const char *name;
    void *self; // the thing it is in
} Fn;
static Fn *fn_bind(Fn *f, void *self) {
    Fn *r = gc_alloc(sizeof *r, 0);
    *r = (Fn){f->f, f->name, self};
    return r;
}
INLINE uint8_t fn_eq(Fn *a, Fn *b) { return a->f == b->f && a->self == b->self; }

// ---------------------------------------------------------------- lists

#define DEFSORT(NAME, T, LESS)                                                    \
    static void NAME(T *a, int64_t n) {                                           \
        for (int64_t s = 0; s < n; s += 16) {                                     \
            int64_t e = s + 16 < n ? s + 16 : n;                                  \
            for (int64_t i = s + 1; i < e; i++) {                                 \
                T x = a[i];                                                       \
                int64_t j = i;                                                    \
                while (j > s && LESS(x, a[j - 1])) a[j] = a[j - 1], j--;          \
                a[j] = x;                                                         \
            }                                                                     \
        }                                                                         \
        if (n <= 16) return;                                                      \
        T *tmp = malloc((size_t)n * sizeof(T)), *from = a, *to = tmp;             \
        if (!tmp) out_of_memory();                                                \
        for (int64_t w = 16; w < n; w *= 2) {                                     \
            for (int64_t s = 0; s < n; s += 2 * w) {                              \
                int64_t m = s + w < n ? s + w : n, e = s + 2 * w < n ? s + 2 * w : n; \
                int64_t i = s, j = m, k = s;                                      \
                while (i < m && j < e) {                                          \
                    int r = LESS(from[j], from[i]);                               \
                    to[k++] = r ? from[j] : from[i];                              \
                    j += r;                                                       \
                    i += !r;                                                      \
                }                                                                 \
                while (i < m) to[k++] = from[i++];                                \
                while (j < e) to[k++] = from[j++];                                \
            }                                                                     \
            T *x = from;                                                          \
            from = to;                                                            \
            to = x;                                                               \
        }                                                                         \
        if (from != a) memcpy(a, from, (size_t)n * sizeof(T));                    \
        free(tmp);                                                                \
    }

#define DEFLIST(N, T, ATOMIC)                                                     \
    typedef struct {                                                              \
        int64_t len, cap;                                                         \
        T *data;                                                                  \
    } List##N;                                                                    \
    INLINE List##N *l##N##_new(int64_t cap) {                                     \
        if (cap > LIST_MAX) out_of_memory();                                      \
        size_t bytes = (size_t)cap * sizeof(T);                                   \
        T *data = bytes > 64 ? gc_alloc(bytes, ATOMIC) : NULL;                    \
        List##N *l = gc_alloc(sizeof *l + (bytes > 64 ? 0 : bytes), 0);           \
        if (bytes <= 64) data = (T *)(l + 1);                                     \
        l->len = 0;                                                               \
        l->cap = cap;                                                             \
        l->data = data;                                                           \
        return l;                                                                 \
    }                                                                             \
    static __attribute__((noinline)) void l##N##_grow(List##N *l) {               \
        int64_t cap = l->cap ? l->cap * 2 : 4;                                    \
        if (cap > LIST_MAX) out_of_memory();                                      \
        T *data = gc_alloc((size_t)cap * sizeof(T), ATOMIC);                      \
        if (l->len) memcpy(data, l->data, (size_t)l->len * sizeof(T));            \
        l->data = data;                                                           \
        l->cap = cap;                                                             \
    }                                                                             \
    INLINE void l##N##_add(List##N *l, T x) {                                     \
        if (unlikely(l->len == l->cap)) l##N##_grow(l);                           \
        l->data[l->len++] = x;                                                    \
    }                                                                             \
    INLINE T *l##N##_at(List##N *l, int64_t i, int line) {                        \
        if (unlikely((uint64_t)i >= (uint64_t)l->len)) i = index_slow(i, l->len, line, "list", "item"); \
        return &l->data[i];                                                       \
    }                                                                             \
    static void l##N##_insert(List##N *l, int64_t i, T x, int line) {             \
        if (i != l->len) i = l##N##_at(l, i, line) - l->data;                     \
        if (l->len == l->cap) l##N##_grow(l);                                     \
        SPEED_DOING(SPEED_MOVE, l->len - i);                                      \
        memmove(l->data + i + 1, l->data + i, (size_t)(l->len - i) * sizeof(T));  \
        l->data[i] = x;                                                           \
        l->len++;                                                                 \
    }                                                                             \
    static T l##N##_remove_at(List##N *l, int64_t i, int line) {                  \
        T *p = l##N##_at(l, i, line), x = *p;                                     \
        i = p - l->data;                                                          \
        SPEED_DOING(SPEED_MOVE, l->len - i);                                      \
        l->len--;                                                                 \
        memmove(p, p + 1, (size_t)(l->len - i) * sizeof(T));                      \
        return x;                                                                 \
    }                                                                             \
    INLINE T l##N##_pop(List##N *l, int line) {                                   \
        if (unlikely(!l->len)) fail(line, "this list is empty, there is nothing to pop"); \
        return l->data[--l->len];                                                 \
    }                                                                             \
    static void l##N##_reverse(List##N *l) {                                      \
        for (int64_t i = 0, j = l->len - 1; i < j; i++, j--) {                    \
            T x = l->data[i];                                                     \
            l->data[i] = l->data[j];                                              \
            l->data[j] = x;                                                       \
        }                                                                         \
    }                                                                             \
    static void l##N##_shuffle(List##N *l) {                                      \
        for (int64_t i = l->len - 1; i > 0; i--) {                                \
            int64_t j = (int64_t)rng_below((uint64_t)i + 1);                      \
            T x = l->data[i];                                                     \
            l->data[i] = l->data[j];                                              \
            l->data[j] = x;                                                       \
        }                                                                         \
    }                                                                             \
    static T l##N##_pick(List##N *l, int line) {                                  \
        if (!l->len) fail(line, "can't pick from an empty list");                 \
        return l->data[rng_below((uint64_t)l->len)];                              \
    }                                                                             \
    static List##N *l##N##_slice(List##N *l, int64_t a, int64_t b) {              \
        slice_fix(&a, &b, l->len);                                                \
        List##N *r = l##N##_new(b - a);                                           \
        r->len = b - a;                                                           \
        if (r->len) memcpy(r->data, l->data + a, (size_t)r->len * sizeof(T));     \
        return r;                                                                 \
    }                                                                             \
    static List##N *l##N##_concat(List##N *a, List##N *b) {                       \
        List##N *r = l##N##_new(a->len + b->len);                                 \
        r->len = a->len + b->len;                                                 \
        if (a->len) memcpy(r->data, a->data, (size_t)a->len * sizeof(T));         \
        if (b->len) memcpy(r->data + a->len, b->data, (size_t)b->len * sizeof(T)); \
        return r;                                                                 \
    }                                                                             \
    static List##N *l##N##_repeat(List##N *l, int64_t n) {                        \
        int64_t total = 0;                                                        \
        if (n > 0 && __builtin_mul_overflow(l->len, n, &total)) out_of_memory();  \
        List##N *r = l##N##_new(total);                                           \
        r->len = total;                                                           \
        T *to = r->data;                                                          \
        if (l->len == 1) {                                                        \
            T x = l->data[0];                                                     \
            for (int64_t i = 0; i < total; i++) to[i] = x;                        \
        } else                                                                    \
            for (int64_t i = 0; i < total; i += l->len) memcpy(to + i, l->data, (size_t)l->len * sizeof(T)); \
        return r;                                                                 \
    }                                                                             \
    static int64_t l##N##_find(List##N *l, T x, const Type *t) {                  \
        SPEED_DOING(SPEED_LOOK, l->len);                                          \
        for (int64_t i = 0; i < l->len; i++)                                      \
            if (EQ_##N(l->data[i], x, t)) return i;                               \
        return -1;                                                                \
    }                                                                             \
    static void l##N##_remove(List##N *l, T x, const Type *t) {                   \
        int64_t i = l##N##_find(l, x, t);                                         \
        if (i >= 0) l##N##_remove_at(l, i, 0);                                    \
    }

typedef void *Ptr;
#define EQ_I(a, b, t) ((a) == (b))
#define EQ_F(a, b, t) ((a) == (b))
#define EQ_B(a, b, t) ((a) == (b))
#define EQ_P(a, b, t) ((a) == (b) || slot_eq(&(a), &(b), t, 0))
DEFLIST(I, int64_t, 1)
DEFLIST(F, double, 1)
DEFLIST(B, uint8_t, 1)
DEFLIST(P, Ptr, 0)

#define LESS_NUM(a, b) ((a) < (b))
#define LESS_TEXT(a, b) (t_cmp(a, b) < 0)
DEFSORT(merge_I, int64_t, LESS_NUM)
DEFSORT(sort_B, uint8_t, LESS_NUM)

// Radix sort: 8 bits at a time, skipping the bytes that are the same everywhere.
static void sort_I(int64_t *a, int64_t n) {
    if (n < 400) {
        merge_I(a, n);
        return;
    }
    static TLS int64_t counts[8][256];
    memset(counts, 0, sizeof counts);
    for (int64_t i = 0; i < n; i++) {
        uint64_t x = (uint64_t)a[i] ^ (1ull << 63);
        for (int d = 0; d < 8; d++) counts[d][(x >> (d * 8)) & 255]++;
    }
    int64_t *tmp = malloc((size_t)n * sizeof *tmp), *from = a, *to = tmp;
    if (!tmp) out_of_memory();
    for (int d = 0; d < 8; d++) {
        int64_t *c = counts[d], pos = 0;
        uint64_t flip = d == 7 ? 128 : 0;
        if (c[(((uint64_t)a[0] >> (d * 8)) & 255) ^ flip] == n) continue;
        for (int i = 0; i < 256; i++) {
            int64_t k = c[i];
            c[i] = pos;
            pos += k;
        }
        for (int64_t i = 0; i < n; i++) to[c[(((uint64_t)from[i] >> (d * 8)) & 255) ^ flip]++] = from[i];
        int64_t *x = from;
        from = to;
        to = x;
    }
    if (from != a) memcpy(a, from, (size_t)n * sizeof *a);
    free(tmp);
}
// Decimals: their bits sort like whole numbers once the negative ones are flipped.
INLINE int64_t f_order(double d) {
    if (d != d) return INT64_MAX; // not a number has a sign that depends on the processor: always last
    int64_t k;
    memcpy(&k, &d, 8);
    return k ^ (int64_t)((uint64_t)(k >> 63) >> 1);
}
static void sort_F(double *a, int64_t n) {
    int64_t *b = malloc((size_t)(n + 1) * sizeof *b);
    if (!b) out_of_memory();
    for (int64_t i = 0; i < n; i++) b[i] = f_order(a[i]);
    sort_I(b, n);
    for (int64_t i = 0; i < n; i++) b[i] ^= (int64_t)((uint64_t)(b[i] >> 63) >> 1);
    memcpy(a, b, (size_t)n * sizeof *a);
    free(b);
}
// Texts: compare the first 8 bytes at once, look further only when they are equal.
typedef struct {
    uint64_t head;
    void *t;
} TextItem;
#define LESS_HEAD(a, b) ((a).head != (b).head ? (a).head < (b).head : t_cmp((a).t, (b).t) < 0)
DEFSORT(sort_heads, TextItem, LESS_HEAD)
static TextItem text_item(Text *t) {
    uint64_t h = 0;
    memcpy(&h, t->data, t->len < 8 ? (size_t)t->len : 8);
    return (TextItem){__builtin_bswap64(h), t};
}
static void sort_P(Ptr *a, int64_t n) {
    TextItem *s = malloc((size_t)(n + 1) * sizeof *s);
    if (!s) out_of_memory();
    for (int64_t i = 0; i < n; i++) s[i] = text_item(a[i]);
    sort_heads(s, n);
    for (int64_t i = 0; i < n; i++) a[i] = s[i].t;
    free(s);
}

// sort things by one of their fields
typedef struct {
    uint64_t key; // in the order of the field
    void *p;
} SortItem;
#define LESS_KEY(a, b) ((a).key < (b).key)
DEFSORT(merge_items, SortItem, LESS_KEY)
static void sort_items(SortItem *a, int64_t n) { // like sort_I
    if (n < 400) {
        merge_items(a, n);
        return;
    }
    static TLS int64_t counts[8][256];
    memset(counts, 0, sizeof counts);
    for (int64_t i = 0; i < n; i++)
        for (int d = 0; d < 8; d++) counts[d][(a[i].key >> (d * 8)) & 255]++;
    SortItem *tmp = malloc((size_t)n * sizeof *tmp), *from = a, *to = tmp;
    if (!tmp) out_of_memory();
    for (int d = 0; d < 8; d++) {
        int64_t *c = counts[d], pos = 0;
        if (c[(a[0].key >> (d * 8)) & 255] == n) continue;
        for (int i = 0; i < 256; i++) {
            int64_t k = c[i];
            c[i] = pos;
            pos += k;
        }
        for (int64_t i = 0; i < n; i++) to[c[(from[i].key >> (d * 8)) & 255]++] = from[i];
        SortItem *x = from;
        from = to;
        to = x;
    }
    if (from != a) memcpy(a, from, (size_t)n * sizeof *a);
    free(tmp);
}
typedef struct {
    TextItem text;
    void *p;
} NamedItem;
#define LESS_NAMED(a, b) LESS_HEAD((a).text, (b).text)
DEFSORT(sort_named, NamedItem, LESS_NAMED)
static void sort_by(ListP *l, size_t off, int kind) {
    int64_t n = l->len;
    if (kind == K_TEXT) {
        NamedItem *s = malloc((size_t)(n + 1) * sizeof *s);
        if (!s) out_of_memory();
        for (int64_t i = 0; i < n; i++) s[i] = (NamedItem){text_item(*(Text **)((char *)l->data[i] + off)), l->data[i]};
        sort_named(s, n);
        for (int64_t i = 0; i < n; i++) l->data[i] = s[i].p;
        free(s);
        return;
    }
    SortItem *s = malloc((size_t)(n + 1) * sizeof *s);
    if (!s) out_of_memory();
    for (int64_t i = 0; i < n; i++) {
        char *p = l->data[i];
        int64_t k = 0;
        if (kind == K_DEC) k = f_order(*(double *)(p + off) + 0.0); // -0 and 0 are equal
        else memcpy(&k, p + off, kind == K_BOOL ? 1 : 8);
        s[i] = (SortItem){(uint64_t)k ^ (1ull << 63), p};
    }
    sort_items(s, n);
    for (int64_t i = 0; i < n; i++) l->data[i] = s[i].p;
    free(s);
}

// sort any list with what a function gave for each item
static void sort_with(void *list, size_t size, void *all, int kind, int line) {
    ListP *l = list, *keys = all; // every list has the same shape
    int64_t n = keys->len;
    if (l->len != n) fail(line, "this list changed while it was being sorted");
    char *old = malloc((size_t)n * size + 1), *to = (char *)l->data;
    NamedItem *s = malloc((size_t)(n + 1) * sizeof *s);
    SortItem *k = (SortItem *)s;
    if (!old || !s) out_of_memory();
    if (n) memcpy(old, to, (size_t)n * size);
    for (int64_t i = 0; i < n; i++) {
        char *p = old + (size_t)i * size;
        int64_t x = 0;
        if (kind == K_TEXT) {
            s[i] = (NamedItem){text_item(keys->data[i]), p};
            continue;
        }
        if (kind == K_DEC) x = f_order(((double *)(void *)keys->data)[i] + 0.0); // -0 and 0 are equal
        else if (kind == K_BOOL) x = ((uint8_t *)(void *)keys->data)[i];
        else x = ((int64_t *)(void *)keys->data)[i];
        k[i] = (SortItem){(uint64_t)x ^ (1ull << 63), p};
    }
    if (kind == K_TEXT) sort_named(s, n);
    else sort_items(k, n);
    for (int64_t i = 0; i < n; i++) memcpy(to + (size_t)i * size, kind == K_TEXT ? s[i].p : k[i].p, size);
    free(old);
    free(s);
}

static int64_t sum_I(ListI *l, int line) {
    int64_t s = 0;
    for (int64_t i = 0; i < l->len; i++) s = i_add(s, l->data[i], line);
    return s;
}
static double sum_F(ListF *l, int line) {
    (void)line;
    double s = 0;
    for (int64_t i = 0; i < l->len; i++) s += l->data[i];
    return s;
}
#define DEFBEST(NAME, N, T, BETTER)                                               \
    static T NAME(List##N *l, int line) {                                         \
        if (!l->len) fail(line, "this list is empty, so it has no smallest or biggest item"); \
        T r = l->data[0];                                                         \
        for (int64_t i = 1; i < l->len; i++)                                      \
            if (BETTER(l->data[i], r)) r = l->data[i];                            \
        return r;                                                                 \
    }
#define MORE_NUM(a, b) ((a) > (b))
#define MORE_TEXT(a, b) (t_cmp(a, b) > 0)
DEFBEST(min_I, I, int64_t, LESS_NUM)
DEFBEST(max_I, I, int64_t, MORE_NUM)
DEFBEST(min_F, F, double, LESS_NUM)
DEFBEST(max_F, F, double, MORE_NUM)
DEFBEST(min_P, P, Ptr, LESS_TEXT)
DEFBEST(max_P, P, Ptr, MORE_TEXT)

static ListI *range_list(int64_t a, int64_t b, int64_t step, int line) {
    if (!step) fail(line, "step can't be zero");
    ListI *l = lI_new(0);
    while (step > 0 ? a <= b : a >= b) {
        lI_add(l, a);
        if (__builtin_add_overflow(a, step, &a)) break;
    }
    return l;
}
static int64_t range_count_I(int64_t a, int64_t b, int64_t step, int line) {
    if (!step) fail(line, "step can't be zero");
    if (step > 0 ? a > b : a < b) return 0;
    uint64_t gap = step > 0 ? (uint64_t)b - (uint64_t)a : (uint64_t)a - (uint64_t)b;
    uint64_t n = gap / (step > 0 ? (uint64_t)step : 0 - (uint64_t)step);
    if (n >= (uint64_t)LIST_MAX) out_of_memory();
    return (int64_t)n + 1;
}
static int64_t range_count_F(double a, double b, double step, int line) {
    if (step == 0) fail(line, "step can't be zero");
    double n = floor((b - a) / step + 1e-9);
    if (n >= (double)LIST_MAX) out_of_memory();
    return n >= 0 ? (int64_t)n + 1 : 0;
}
static ListP *t_split(Text *t, Text *sep, int line) {
    ListP *l = lP_new(0);
    const char *p = t->data, *end = p + t->len, *q;
    if (!sep) { // words
        for (;;) {
            while (p < end && is_space(*p)) p++;
            if (p == end) return l;
            q = p;
            while (p < end && !is_space(*p)) p++;
            lP_add(l, t_new(q, (size_t)(p - q)));
        }
    }
    if (!sep->len) fail(line, "split needs a separator, like split(\",\")");
    while ((q = mem_find(p, (size_t)(end - p), sep->data, (size_t)sep->len))) {
        lP_add(l, t_new(p, (size_t)(q - p)));
        p = q + sep->len;
    }
    lP_add(l, t_new(p, (size_t)(end - p)));
    return l;
}
static ListP *t_lines(Text *t) {
    ListP *l = lP_new(0);
    const char *p = t->data, *end = p + t->len;
    while (p < end) {
        const char *q = memchr(p, '\n', (size_t)(end - p));
        if (!q) q = end;
        lP_add(l, t_new(p, (size_t)(q - p - (q > p && q[-1] == '\r'))));
        p = q + 1;
    }
    return l;
}

// ---------------------------------------------------------------- maps
// Items stay in the order they were added (like Python).

typedef union {
    int64_t i;
    double f;
    void *p;
} Val;
typedef struct {
    Val key, val;
    uint32_t hash, live;
} Entry;
typedef struct {
    int64_t len, used, cap; // used counts removed items too
    Entry *items;
    uint32_t *index; // position in items + 1, 0 = free
    int64_t mask;
    int64_t atomic;
} Map;

INLINE uint64_t mix(uint64_t a, uint64_t b) {
    unsigned __int128 r = (unsigned __int128)a * b;
    return (uint64_t)r ^ (uint64_t)(r >> 64);
}
INLINE uint32_t hash_int(int64_t k) {
    uint64_t h = mix((uint64_t)k ^ 0x9E3779B97F4A7C15ull, 0xD6E8FEB86659FD93ull);
    return (uint32_t)(h ^ (h >> 32));
}
static uint32_t hash_text(Text *t) {
    const char *p = t->data;
    int64_t n = t->len;
    uint64_t h = 0x9E3779B97F4A7C15ull ^ (uint64_t)n, w;
    while (n >= 8) {
        memcpy(&w, p, 8);
        h = mix(h ^ w, 0xD6E8FEB86659FD93ull);
        p += 8;
        n -= 8;
    }
    w = 0;
    memcpy(&w, p, (size_t)n);
    h = mix(h ^ w, 0xA0761D6478BD642Full);
    return (uint32_t)(h ^ (h >> 32));
}
static Map *map_new(int atomic) {
    Map *m = gc_alloc(sizeof *m, 0);
    memset(m, 0, sizeof *m);
    m->mask = -1;
    m->atomic = atomic;
    return m;
}
INLINE Entry *map_find(Map *m, Val k, uint32_t h, int text) {
    if (unlikely(!m->len)) return NULL;
    for (uint64_t i = h & (uint64_t)m->mask;; i = (i + 1) & (uint64_t)m->mask) {
        uint32_t x = m->index[i];
        if (!x) return NULL;
        Entry *e = &m->items[x - 1];
        if (e->hash == h && e->live && (text ? t_eq(e->key.p, k.p) : e->key.i == k.i)) return e;
    }
}
static __attribute__((noinline)) void map_resize(Map *m) {
    int64_t cap = 8;
    while (cap < m->len * 2) cap *= 2; // also squeezes out removed items
    if (cap > (sizeof(size_t) == 8 ? 1ll << 31 : 1ll << 25)) out_of_memory();
    Entry *items = gc_alloc((size_t)cap * sizeof(Entry), (int)m->atomic);
    int64_t n = 0, slots = cap * 2;
    uint32_t *index = gc_alloc((size_t)slots * 4, 1);
    memset(index, 0, (size_t)slots * 4);
    for (int64_t i = 0; i < m->used; i++) {
        if (!m->items[i].live) continue;
        items[n] = m->items[i];
        uint64_t s = items[n].hash & (uint64_t)(slots - 1);
        while (index[s]) s = (s + 1) & (uint64_t)(slots - 1);
        index[s] = (uint32_t)++n;
    }
    m->items = items;
    m->index = index;
    m->used = n;
    m->cap = cap;
    m->mask = slots - 1;
}
INLINE Val *map_put(Map *m, Val k, int text) { // finds or creates
    uint32_t h = text ? hash_text(k.p) : hash_int(k.i);
    Entry *e = map_find(m, k, h, text);
    if (e) return &e->val;
    if (unlikely(m->used == m->cap)) map_resize(m);
    uint64_t s = h & (uint64_t)m->mask;
    while (m->index[s]) s = (s + 1) & (uint64_t)m->mask;
    e = &m->items[m->used++];
    m->index[s] = (uint32_t)m->used;
    m->len++;
    e->key = k;
    e->hash = h;
    e->live = 1;
    return &e->val;
}
INLINE Entry *map_look(Map *m, Val k, int text) { return map_find(m, k, text ? hash_text(k.p) : hash_int(k.i), text); }
COLD _Noreturn void map_missing(Val k, int text, int line) {
    if (text) {
        Text *t = k.p;
        fail(line, "\"%.*s\" is not in this map (check with `in`, or use get)", (int)(t->len > 60 ? 60 : t->len), t->data);
    }
    fail(line, "%lld is not in this map (check with `in`, or use get)", (long long)k.i);
}
INLINE Val *map_at(Map *m, Val k, int text, int line) {
    Entry *e = map_look(m, k, text);
    if (unlikely(!e)) map_missing(k, text, line);
    return &e->val;
}
static void map_remove(Map *m, Val k, int text) {
    Entry *e = map_look(m, k, text);
    if (!e) return;
    e->live = 0;
    e->key.p = e->val.p = NULL;
    m->len--;
}
static void map_clear(Map *m) {
    int64_t atomic = m->atomic;
    memset(m, 0, sizeof *m);
    m->mask = -1;
    m->atomic = atomic;
}
static Map *map_copy(Map *m) {
    Map *r = gc_alloc(sizeof *r, 0);
    *r = *m;
    if (m->cap) map_resize(r);
    return r;
}

// ---------------------------------------------------------------- show and ==

typedef struct {
    char *p;
    size_t len, cap;
} Show;
static void sh(Show *s, const char *p, size_t n) {
    if (!n) return;
    if (s->len + n > s->cap) {
        s->cap = (s->len + n) * 2 + 64;
        s->p = s->cap > s->len + n ? realloc(s->p, s->cap) : NULL;
        if (!s->p) out_of_memory();
    }
    memcpy(s->p + s->len, p, n);
    s->len += n;
}
#define SH(s, lit) sh(s, lit, sizeof lit - 1)
INLINE size_t slot_size(const Type *t) { return t->kind == K_BOOL ? 1 : t->kind >= K_TEXT ? sizeof(void *) : 8; }
INLINE Val slot_read(const void *slot, const Type *t) {
    Val v = {0};
    memcpy(&v, slot, slot_size(t));
    return v;
}
static void show(Show *s, const void *slot, const Type *t, int depth) {
    char b[40];
    if (t->kind == K_BOOL) {
        if (*(const uint8_t *)slot) SH(s, "true");
        else SH(s, "false");
        return;
    }
    Val v = slot_read(slot, t);
    if (depth > 8 && t->kind >= K_LIST) {
        SH(s, "...");
        return;
    }
    switch (t->kind) {
    case K_INT: sh(s, b, fmt_int(b, v.i)); break;
    case K_DEC: sh(s, b, fmt_dec(b, v.f)); break;
    case K_TEXT: {
        Text *x = v.p;
        if (depth) SH(s, "\"");
        sh(s, x->data, (size_t)x->len);
        if (depth) SH(s, "\"");
        break;
    }
    case K_LIST: {
        ListP *l = v.p; // every list has the same shape
        SH(s, "[");
        for (int64_t i = 0; i < l->len; i++) {
            if (i) SH(s, ", ");
            show(s, (const char *)l->data + (size_t)i * slot_size(t->a), t->a, depth + 1);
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
            show(s, &m->items[i].key, t->a, depth + 1);
            SH(s, ": ");
            show(s, &m->items[i].val, t->b, depth + 1);
        }
        SH(s, "}");
        break;
    }
    case K_THING:
        sh(s, t->name, strlen(t->name));
        SH(s, "(");
        for (int i = 0; i < t->fields; i++) {
            if (i) SH(s, ", ");
            sh(s, t->names[i], strlen(t->names[i]));
            SH(s, "=");
            show(s, (const char *)v.p + t->offsets[i], t->types[i], depth + 1);
        }
        SH(s, ")");
        break;
    case K_FUNC: {
        Fn *f = v.p;
        sh(s, f->name, strlen(f->name));
        break;
    }
    }
}
static uint8_t slot_eq(const void *a, const void *b, const Type *t, int depth) {
    if (t->kind == K_BOOL) return *(const uint8_t *)a == *(const uint8_t *)b;
    Val x = slot_read(a, t), y = slot_read(b, t);
    if (t->kind == K_DEC) return x.f == y.f;
    if (x.i == y.i) return 1;
    if (depth > 200) return 0;
    if (t->kind == K_TEXT) return t_eq(x.p, y.p);
    if (t->kind == K_FUNC) return fn_eq(x.p, y.p);
    if (t->kind == K_LIST) {
        ListP *l = x.p, *r = y.p;
        if (l->len != r->len) return 0;
        size_t z = slot_size(t->a);
        for (int64_t i = 0; i < l->len; i++)
            if (!slot_eq((char *)l->data + (size_t)i * z, (char *)r->data + (size_t)i * z, t->a, depth + 1)) return 0;
        return 1;
    }
    if (t->kind == K_MAP) {
        Map *l = x.p, *r = y.p;
        if (l->len != r->len) return 0;
        for (int64_t i = 0; i < l->used; i++) {
            if (!l->items[i].live) continue;
            Entry *e = map_look(r, l->items[i].key, t->a->kind == K_TEXT);
            if (!e || !slot_eq(&l->items[i].val, &e->val, t->b, depth + 1)) return 0;
        }
        return 1;
    }
    return 0; // whole numbers, and things: only equal to themselves
}
static Text *t_from_any(void *p, const Type *t) {
    Show s = {0};
    show(&s, &p, t, 0);
    Text *r = t_new(s.p, s.len);
    free(s.p);
    return r;
}
static Text *lP_join(ListP *l, Text *sep) {
    int64_t len = 0;
    for (int64_t i = 0; i < l->len; i++) len += ((Text *)l->data[i])->len + (i ? sep->len : 0);
    if (!len) return &t_empty;
    char *d;
    Text *t = t_alloc(len, &d);
    for (int64_t i = 0; i < l->len; i++) {
        Text *x = l->data[i];
        if (i) memcpy(d, sep->data, (size_t)sep->len), d += sep->len;
        memcpy(d, x->data, (size_t)x->len);
        d += x->len;
    }
    return t;
}
static Text *l_join(void *l, Text *sep, const Type *item) {
    if (item->kind == K_TEXT) return lP_join(l, sep);
    Show s = {0};
    size_t z = slot_size(item);
    for (int64_t i = 0; i < ((ListP *)l)->len; i++) {
        if (i) sh(&s, sep->data, (size_t)sep->len);
        show(&s, (char *)((ListP *)l)->data + (size_t)i * z, item, 0);
    }
    Text *r = t_new(s.p, s.len);
    free(s.p);
    return r;
}
INLINE void out_text(Text *t) { out_bytes(t->data, (size_t)t->len); }
static void out_int(int64_t v) {
    char b[24];
    out_bytes(b, fmt_int(b, v));
}
static void out_dec(double v) {
    char b[40];
    out_bytes(b, fmt_dec(b, v));
}
static void out_any(void *p, const Type *t) {
    Show s = {0};
    show(&s, &p, t, 0);
    out_bytes(s.p, s.len);
    free(s.p);
}

// ---------------------------------------------------------------- the outside world

static Text *ask(Text *prompt, int line_number) {
#ifdef __wasm__
    if (!waking) {
        if (prompt) out_text(prompt);
        out_flush();
        if (!page_ask(no_pause)) fail(line_number, "there is nobody to answer: the input is closed");
        if (!no_pause) {
            pausing = 1;
            return NULL;
        }
    }
    waking = 0;
    return t_new(given, given_n);
#endif
    if (prompt) out_text(prompt);
    out_flush();
    char *line = NULL;
    size_t n = 0, cap = 0;
#ifdef _WIN32
    HANDLE in = GetStdHandle(STD_INPUT_HANDLE);
    DWORD mode;
    if (GetConsoleMode(in, &mode)) { // a real console: read wide letters so accents work
        static wchar_t w[8192];
        DWORD got = 0;
        if (!ReadConsoleW(in, w, 8191, &got, NULL)) got = 0;
        while (got && (w[got - 1] == L'\n' || w[got - 1] == L'\r')) got--;
        if (!got) return &t_empty;
        int size = WideCharToMultiByte(CP_UTF8, 0, w, (int)got, NULL, 0, NULL, NULL);
        char *d;
        Text *t = t_alloc(size, &d);
        WideCharToMultiByte(CP_UTF8, 0, w, (int)got, d, size, NULL, NULL);
        return t;
    }
#endif
    int c;
    while ((c = getchar()) != EOF && c != '\n') {
        if (n == cap) {
            cap = cap ? cap * 2 : 128;
            line = realloc(line, cap);
            if (!line) out_of_memory();
        }
        line[n++] = (char)c;
    }
    if (c == EOF && !n) { // else a program that asks again and again would never stop
        free(line);
        fail(line_number, "there is nobody to answer: the input is closed");
    }
    if (n && line[n - 1] == '\r') n--;
    Text *t = t_new(line, n);
    free(line);
    return t;
}
#ifdef _WIN32
typedef wchar_t PathChar; // Windows wants wide letters
#else
typedef char PathChar;
#endif
// a path for the system, with room for 2 more letters; to be freed
static PathChar *sys_path(Text *path) {
    size_t n = (size_t)path->len;
    PathChar *p = calloc(n + 3, sizeof *p);
    if (!p) out_of_memory();
#ifdef _WIN32
    if (n) MultiByteToWideChar(CP_UTF8, 0, path->data, (int)n, p, (int)n);
#else
    memcpy(p, path->data, n);
#endif
    return p;
}
static FILE *file_open(Text *path, const char *mode) {
    PathChar *p = sys_path(path);
#ifdef _WIN32
    wchar_t wm[3] = {(wchar_t)mode[0], (wchar_t)mode[1], 0};
    FILE *f = _wfopen(p, wm);
#else
    FILE *f = fopen(p, mode);
#endif
    free(p);
    return f;
}
static int path_kind(Text *path) { // 0: nothing there, 1: a file, 2: a folder
    PathChar *p = sys_path(path);
#ifdef _WIN32
    DWORD a = GetFileAttributesW(p);
    int kind = a == INVALID_FILE_ATTRIBUTES ? 0 : a & FILE_ATTRIBUTE_DIRECTORY ? 2 : 1;
#else
    struct stat s;
    int kind = stat(p, &s) ? 0 : S_ISDIR(s.st_mode) ? 2 : 1;
#endif
    free(p);
    return kind;
}
COLD _Noreturn void file_fail(Text *path, const char *what, int line) {
    const char *why = strerror(errno);
    fail(line, "can't %s the file \"%.*s\" (%s)", what, (int)(path->len > 200 ? 200 : path->len), path->data, why);
}
static Text *read_file(Text *path, int line) {
    FILE *f = file_open(path, "rb");
    if (!f) file_fail(path, "read", line);
    char *b = NULL;
    size_t n = 0, cap = 0;
    for (;;) {
        if (n == cap) {
            cap = cap ? cap * 2 : 65536;
            b = realloc(b, cap);
            if (!b) out_of_memory();
        }
        size_t got = fread(b + n, 1, cap - n, f);
        if (!got) break;
        n += got;
    }
    if (ferror(f)) file_fail(path, "read", line);
    fclose(f);
    size_t skip = n >= 3 && !memcmp(b, "\xEF\xBB\xBF", 3) ? 3 : 0;
    Text *t = t_new(b + skip, n - skip);
    free(b);
    return t;
}
static void write_file(Text *path, Text *t, const char *mode, int line) {
    FILE *f = file_open(path, mode);
    if (!f) file_fail(path, "write", line);
    size_t w = fwrite(t->data, 1, (size_t)t->len, f);
    if (fclose(f) || w != (size_t)t->len) file_fail(path, "write", line);
}
static void delete_file(Text *path, int line) {
    PathChar *p = sys_path(path);
#ifdef _WIN32
    int bad = _wunlink(p);
#else
    int bad = unlink(p);
#endif
    free(p);
    if (bad) file_fail(path, "delete", line);
}
static void make_folder(Text *path, int line) { // and the ones above it
    PathChar *p = sys_path(path);
    for (size_t i = 1; path->len && p[i - 1]; i++) {
        PathChar c = p[i];
#ifdef _WIN32
        if (c == '\\') c = '/';
#endif
        if (c && c != '/') continue;
        p[i] = 0;
#ifdef _WIN32
        _wmkdir(p);
#else
        mkdir(p, 0777);
#endif
        p[i] = c;
    }
    free(p);
    if (path_kind(path) != 2) fail(line, "can't make the folder \"%.*s\"", (int)(path->len > 200 ? 200 : path->len), path->data);
}
static ListP *list_files(Text *path, int line) { // names of the files and folders inside, sorted
    ListP *l = lP_new(0);
    if (path_kind(path) != 2) fail(line, "the folder \"%.*s\" doesn't exist", (int)(path->len > 200 ? 200 : path->len), path->data);
    PathChar *p = sys_path(path);
#ifdef _WIN32
    size_t n = wcslen(p);
    p[n] = '/';
    p[n + 1] = '*';
    WIN32_FIND_DATAW d;
    HANDLE h = FindFirstFileW(p, &d);
    if (h != INVALID_HANDLE_VALUE) {
        do {
            if (!wcscmp(d.cFileName, L".") || !wcscmp(d.cFileName, L"..")) continue;
            char name[1024];
            int k = WideCharToMultiByte(CP_UTF8, 0, d.cFileName, -1, name, sizeof name, NULL, NULL);
            if (k > 1) lP_add(l, t_new(name, (size_t)k - 1));
        } while (FindNextFileW(h, &d));
        FindClose(h);
    }
#else
    DIR *d = opendir(p);
    struct dirent *e;
    while (d && (e = readdir(d)))
        if (strcmp(e->d_name, ".") && strcmp(e->d_name, "..")) lP_add(l, t_new(e->d_name, strlen(e->d_name)));
    if (d) closedir(d);
#endif
    free(p);
    sort_P(l->data, l->len);
    return l;
}
COLD _Noreturn void fail_text(Text *t, int line) {
    char msg[1024];
    snprintf(msg, sizeof msg, "%.*s", (int)(t->len > 1000 ? 1000 : t->len), t->data);
    if (!file_names[line >> 20]) translate('.', msg, sizeof msg); // from a module: it is one of ours
    fail_with(line, msg);
}

// Colors only when a person is looking: a file or another program gets the plain text.
static Text *color_text(Text *t, Text *name, int line) {
    static const char *const names[] = {"red", "green", "yellow", "blue", "pink", "cyan", "white", "gray", "bold"};
    static const char *const codes[] = {"\x1b[31m", "\x1b[32m", "\x1b[33m", "\x1b[34m", "\x1b[35m", "\x1b[36m", "\x1b[97m", "\x1b[90m", "\x1b[1m"};
    for (int i = 0; i < 9; i++) {
        if (strlen(names[i]) != (size_t)name->len || memcmp(names[i], name->data, (size_t)name->len)) continue;
        if (!out_tty || getenv("NO_COLOR")) return t;
        return t_concat(t_concat(t_new(codes[i], strlen(codes[i])), t), t_new("\x1b[0m", 4));
    }
    fail(line, "the color \"%.*s\" doesn't exist (try red, green, yellow, blue, pink, cyan, white, gray or bold)",
         (int)(name->len > 40 ? 40 : name->len), name->data);
}
static void clear_screen(void) {
    out_lock();
    if (out_tty) out_bytes("\x1b[2J\x1b[H", 7);
    out_end();
    out_unlock();
}
static double now_seconds(void) {
#ifdef _WIN32
    FILETIME f;
    GetSystemTimePreciseAsFileTime(&f);
    return (double)(((uint64_t)f.dwHighDateTime << 32 | f.dwLowDateTime) - 116444736000000000ull) / 1e7;
#else
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
#endif
}
static Text *date_text(void) {
    time_t t = time(NULL);
#ifdef _WIN32
    struct tm *l = localtime(&t); // one for each thread here
#elif defined __wasm__
    t += (time_t)page_zone((double)t);
    struct tm room, *l = gmtime_r(&t, &room);
#else
    struct tm room, *l = localtime_r(&t, &room);
#endif
    char b[64];
    return t_new(b, l ? strftime(b, sizeof b, "%Y-%m-%d %H:%M:%S", l) : 0);
}
static void wait_seconds(double s) {
    out_lock();
    out_flush();
    out_unlock();
    if (!(s > 0)) return;
    if (s > 1e9) s = 1e9;
#ifdef __wasm__
    if (waking) waking = 0;
    else if (no_pause) {
        for (double end = now_seconds() + s; now_seconds() < end;) {}
    } else {
        page_wait(s);
        pausing = 1;
    }
#elif defined _WIN32
    for (double ms = s * 1000; ms > 0; ms -= 1e6) Sleep((DWORD)(ms > 1e6 ? 1e6 : ms));
#else
    struct timespec t = {(time_t)s, (long)((s - floor(s)) * 1e9)};
    while (nanosleep(&t, &t) && errno == EINTR) {}
#endif
}
static _Noreturn void quit(void) {
    before_exit();
    exit(0);
}
static int arg_count;
static char **arg_values;
static ListP *args_list(void) {
    ListP *l = lP_new(arg_count);
    for (int i = 1; i < arg_count; i++) lP_add(l, t_new(arg_values[i], strlen(arg_values[i])));
    return l;
}

static void rt_init(int argc, char **argv, void *base) {
    stack_base = (char *)((uintptr_t)base & ~(uintptr_t)7);
    size_t stack = 8u << 20;
#ifdef _WIN32
    stack = 64u << 20; // set by the linker, see src/main.rs
    SetConsoleOutputCP(CP_UTF8);
    _setmode(0, _O_BINARY);
    _setmode(1, _O_BINARY);
    _setmode(2, _O_BINARY);
    out_tty = _isatty(1);
    DWORD mode; // lets old consoles understand colors
    HANDLE screen = GetStdHandle(STD_OUTPUT_HANDLE);
    if (GetConsoleMode(screen, &mode)) SetConsoleMode(screen, mode | 4);
    int wn;
    wchar_t **w = CommandLineToArgvW(GetCommandLineW(), &wn);
    if (w) {
        argc = wn;
        argv = malloc((size_t)(wn + 1) * sizeof *argv);
        for (int i = 0; argv && i < wn; i++) {
            int n = WideCharToMultiByte(CP_UTF8, 0, w[i], -1, NULL, 0, NULL, NULL);
            argv[i] = malloc((size_t)n + 1);
            WideCharToMultiByte(CP_UTF8, 0, w[i], -1, argv[i], n, NULL, NULL);
        }
    }
    uint64_t seed = GetTickCount64() ^ ((uint64_t)GetCurrentProcessId() << 32);
#elif defined __wasm__
    stack = 1u << 20;
    out_tty = 1; // the page shows the colors
    uint64_t seed = 0;
    getentropy(&seed, sizeof seed);
    argc = 1; // the page gives the arguments, one after the other
    for (size_t i = 0; i < given_n; i++) argc += !given[i];
    argv = calloc((size_t)argc + 1, sizeof *argv);
    char *next = given;
    for (int i = 1; argv && i < argc; i++, next += strlen(next) + 1) argv[i] = next;
    given = NULL;
#else
    struct rlimit r;
    if (!getrlimit(RLIMIT_STACK, &r) && r.rlim_cur != RLIM_INFINITY && r.rlim_cur < ((size_t)64 << 20)) stack = (size_t)r.rlim_cur;
    out_tty = isatty(1);
    uint64_t seed = (uint64_t)getpid() << 32;
#endif
    out_live = out_tty || getenv("COLIBRI_LIVE"); // for `coli blocks`
    size_t reserve = stack > (2u << 20) ? 512u << 10 : stack / 4;
    stack_limit = stack_base - (stack - reserve);
    arg_count = argc;
    arg_values = argv;
    gc_init();
    for (int i = 0; i < 128; i++) {
        t_ascii_data[i] = (char)i;
        t_ascii[i] = (Text){1, 1, &t_ascii_data[i], NULL};
    }
    double t = now_seconds();
    uint64_t bits;
    memcpy(&bits, &t, 8);
    rng_start(seed ^ bits ^ (uint64_t)(uintptr_t)base);
#ifdef SPEED
    speed_start();
#endif
}

#ifdef THREADS
// ---------------------------------------------------------------- parallel
// The variables of the program can't change during the loop, because everybody who takes turns,
// the main thread too, works with a memory of its own. At the end, the blocks of these memories
// become blocks of the main memory, without copying anything. Between two loops the workers sleep.

typedef struct Job Job;
typedef void Turns(Job *j, int64_t from, int64_t to, void *mine, int64_t *at);
struct Job {
    Turns *run;
    void *seen;    // the variables that the loop reads
    char *out;     // the results
    uint8_t *keep; // with a test: which ones count
    int64_t count, next;
    int pointers;  // the results are objects
    int cores, at_line;
    size_t stack;  // what a turn can use
    int64_t bad;   // the first turn that failed; later ones are not needed
    int bad_line;
    char bad_text[1024];
};
typedef struct Memory {
    struct Memory *next;
    Bin bins[2][CLASSES];
    Block *larges;
} Memory;
#define WORKER_STACK ((size_t)16 << 20)
#define STACK_RESERVE ((size_t)512 << 10)

#ifndef __wasm__
static struct {
    Door door;
    Bell work, done;
    Job *job;       // the loop that wants workers
    Memory *filled; // by the workers that finished it
    int workers, asleep, busy;
} team = {.door = DOOR, .work = BELL, .done = BELL};
#endif

static int turns_left(Job *j) {
    int64_t next = __atomic_load_n(&j->next, __ATOMIC_RELAXED);
    return next < j->count && next <= __atomic_load_n(&j->bad, __ATOMIC_RELAXED);
}
static __attribute__((noinline)) void take_turns(Job *j) {
    ListP *volatile mine = j->pointers ? lP_new(16) : NULL; // keeps the results alive while this core cleans its memory
    volatile int64_t at = 0;
    Try y = {.prev = NULL};
    try_top = &y;
    if (!TRY(y.jump)) {
        int64_t from = __atomic_load_n(&j->next, __ATOMIC_RELAXED);
        while (turns_left(j)) {
            // less and less at a time, so that everybody finishes together
            int64_t to = from + (j->count - from) / (j->cores * 16) + 1;
            if (!__atomic_compare_exchange_n(&j->next, &from, to, 0, __ATOMIC_RELAXED, __ATOMIC_RELAXED)) continue;
            j->run(j, from, to, mine, (int64_t *)&at);
            from = __atomic_load_n(&j->next, __ATOMIC_RELAXED);
        }
    } else {
        out_lock();
        if (at < j->bad) {
            __atomic_store_n(&j->bad, at, __ATOMIC_RELAXED);
            j->bad_line = try_line;
            memcpy(j->bad_text, try_text, sizeof j->bad_text);
        }
        out_unlock();
    }
    try_top = NULL;
    KEEP(mine);
}
static void memory_give(Memory *m) { // this core forgets its blocks, and is ready for the next loop
    for (int a = 0; a < 2; a++)
        for (int c = 0; c < CLASSES; c++) {
            Bin *b = &bins[a][c];
            if (b->mask) b->cur->alloc[b->group] &= ~b->mask;
            for (Block *k = b->head; k; k = k->next) page_set(k, BLOCK, NULL);
        }
    for (Block *k = larges; k; k = k->next) page_set(k, k->total, NULL);
    memcpy(m->bins, bins, sizeof bins);
    m->larges = larges;
    memory_empty();
}
static void memory_take(Memory *m) { // they become ours
    for (int a = 0; a < 2; a++)
        for (int c = 0; c < CLASSES; c++) {
            Bin *to = &bins[a][c];
            for (Block *k = m->bins[a][c].head, *next; k; k = next) {
                next = k->next;
                page_set(k, BLOCK, k);
                k->next = to->head; // in front of the one in use: looked at after the next cleaning
                to->head = k;
                if (!to->tail) to->tail = k;
                gc_since += BLOCK;
            }
        }
    for (Block *k = m->larges, *next; k; k = next) {
        next = k->next;
        page_set(k, k->total, k);
        k->next = larges;
        larges = k;
        gc_since += k->total;
    }
}

#ifndef __wasm__
static void call_worker(Job *j);
#ifdef _WIN32
static DWORD WINAPI worker_main(void *seed) {
#else
static void *worker_main(void *seed) {
#endif
    Memory m;
    stack_base = (char *)((uintptr_t)__builtin_frame_address(0) & ~(uintptr_t)7);
    in_parallel = 1;
    gc_init();
    rng_start((uint64_t)(uintptr_t)seed);
#ifdef SPEED
    speed_thread();
#endif
    lock(&team.door);
    for (;;) {
        Job *j;
        while (!(j = team.job) || !turns_left(j)) {
            team.asleep++;
            bell_wait(&team.work, &team.door);
            team.asleep--;
        }
        team.busy++;
        call_worker(j);
        call_worker(j);
        unlock(&team.door);
        stack_limit = stack_base - j->stack;
        at_line = j->at_line;
        take_turns(j);
        memory_give(&m);
        lock(&team.door);
        m.next = team.filled;
        team.filled = &m;
        if (!--team.busy) bell_ring(&team.done);
    }
}
// The main thread calls one worker, and each one calls two more: a short loop is over before many
// wake up. If the computer has no room for more threads, those that exist do the work.
static void call_worker(Job *j) {
    if (!turns_left(j)) return;
    if (team.asleep) {
        bell_ring(&team.work);
        return;
    }
    if (team.workers >= j->cores - 1) return;
    void *seed = (void *)(uintptr_t)rng_next();
#ifdef _WIN32
    HANDLE t = CreateThread(NULL, WORKER_STACK, worker_main, seed, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL);
    if (!t) return;
    CloseHandle(t);
#else
    pthread_t t;
    pthread_attr_t a;
    pthread_attr_init(&a);
    pthread_attr_setstacksize(&a, WORKER_STACK);
    pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED);
    int bad = pthread_create(&t, &a, worker_main, seed);
    pthread_attr_destroy(&a);
    if (bad) return;
#endif
    team.workers++;
}
static int core_count(void) {
    static int n;
    if (n) return n;
    const char *e = getenv("COLIBRI_CORES");
    n = e ? atoi(e) : 0;
    if (n < 1) {
#ifdef _WIN32
        n = (int)GetActiveProcessorCount(ALL_PROCESSOR_GROUPS);
#else
        n = (int)sysconf(_SC_NPROCESSORS_ONLN);
#endif
    }
    return n = n < 1 ? 1 : n > 256 ? 256 : n;
}
#endif
// The main thread takes turns too, with a second memory.
static __attribute__((noinline)) void main_turns(Job *j, Memory *m) {
    static Bin main_bins[2][CLASSES];
    static Block ***second_pages;
    Block *main_larges = larges, ***main_pages = pages;
    size_t since = gc_since, limit = gc_limit, words = root_words;
    char *base = stack_base, *low = stack_limit;
    Try *top = try_top;
    memcpy(main_bins, bins, sizeof bins);
    pages = second_pages;
    if (pages) memory_empty();
    else gc_init();
    second_pages = pages;
    stack_base = (char *)((uintptr_t)__builtin_frame_address(0) & ~(uintptr_t)7);
    stack_limit = stack_base - j->stack;
    root_words = 0;
    in_parallel = 1;
#ifdef __wasm__
    char *room = pause_top;
    int clean = no_clean;
    no_clean = 0;
    no_pause++;
#endif
    take_turns(j);
#ifdef __wasm__
    pause_top = room;
    no_clean = clean;
    no_pause--;
#endif
    memory_give(m);
    in_parallel = 0;
    root_words = words;
    stack_limit = low;
    stack_base = base;
    memcpy(bins, main_bins, sizeof bins);
    pages = main_pages;
    larges = main_larges;
    gc_since = since;
    gc_limit = limit;
    try_top = top;
}
// Runs every turn. The results are in j->out, and only the kept ones count.
static void parallel(Job *j, void *mine) {
    j->bad = INT64_MAX;
    if (!j->count) return;
    if (in_parallel) { // a parallel inside a parallel: this core does it alone
        int64_t at;
        j->run(j, 0, j->count, mine, &at);
        return;
    }
    char *here = __builtin_frame_address(0);
    j->stack = here > stack_limit ? (size_t)(here - stack_limit) : 0;
    if (j->stack > WORKER_STACK - STACK_RESERVE) j->stack = WORKER_STACK - STACK_RESERVE;
    j->at_line = at_line;
#ifdef __wasm__
    j->cores = 1;
    Memory m;
    main_turns(j, &m);
    memory_take(&m);
    POLL();
#else
    j->cores = core_count();
    int alone = j->cores == 1 || j->count == 1;
    if (!alone) {
        lock(&team.door);
        team.job = j;
        call_worker(j);
        unlock(&team.door);
    }
    Memory m;
    main_turns(j, &m);
    memory_take(&m);
    if (!alone) {
        lock(&team.door);
        team.job = NULL;
        while (team.busy) bell_wait(&team.done, &team.door);
        Memory *filled = team.filled;
        team.filled = NULL;
        unlock(&team.door);
        for (; filled; filled = filled->next) memory_take(filled);
    }
    if (gc_since > gc_limit) gc_collect(); // a program that only does loops must clean too
#endif
}
#endif
// ---------------------------------------------------------------- the program

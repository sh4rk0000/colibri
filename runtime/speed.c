// ---------------------------------------------------------------- coli speed
// Only in the programs of `coli speed` (see src/speed.rs). A thousand times per second of work, the
// program is stopped for an instant to see at which line it is. The compiler gives the table of
// `speed_places`: from this address on, the code is that of this line, or 0 when it is not a line
// of the user. When the code belongs to nobody, the line is the one that called it.
// The numbers are in a file that `coli` reads at the end, whatever happens to the program.

#ifdef _WIN32
#include <mmsystem.h>
#else
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <sys/time.h>
#endif
#ifdef __APPLE__
#include <mach/mach.h>
#endif
typedef struct {
    uint64_t start, line;
} SpeedPlace;
extern SpeedPlace speed_places[], speed_places_end[];
extern const uint64_t speed_lines[], speed_lines_end[]; // all the lines: `line` above is a number in this list, from 1
#define SPEED_MOST 50000
#define SPEED_CORES 16 // the last one is for all the others
typedef struct {
    uint64_t line, samples, doing[3], bytes, image; // image: the samples since the last image
} SpeedLine;
typedef struct {
    uint64_t lines, samples, other, cleaning, cleaned, images;
    double work, slow[3][3]; // of the images; the slowest ones: seconds, number, line
    double processor; // seconds
    uint64_t cores[SPEED_CORES][4]; // for each thread: times it was looked at, was waiting, couldn't be read, and its work
    SpeedLine line[];
} Speed;
static Speed *speed;
#define SPEED_LONG 50 // a shorter list is quick to look through
enum { SPEED_LOOK, SPEED_MOVE, SPEED_COPY, SPEED_CLEANING, SPEED_NOTHING };
typedef struct {
    char **base;
    volatile int doing;
    int number;
    SpeedLine *volatile helps; // for a thread that never runs the program itself: the line that gave it work
#ifdef _WIN32
    HANDLE thread;
    uint64_t cycles;
#elif defined __APPLE__
    thread_t thread;
    uint64_t used; // microseconds of work until the last sample
#endif
} SpeedCore;
static TLS SpeedCore speed_core = {.doing = SPEED_NOTHING};
static _Thread_local SpeedCore *speed_mine; // NULL: nobody looks at this thread
enum { SPEED_SEEN, SPEED_WAITING, SPEED_REFUSED, SPEED_WORK };
static TLS int64_t speed_left, speed_step;

static double speed_clock(void) {
#ifdef _WIN32
    LARGE_INTEGER c, f;
    QueryPerformanceCounter(&c);
    QueryPerformanceFrequency(&f);
    return (double)c.QuadPart / (double)f.QuadPart;
#else
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec / 1e9;
#endif
}
static SpeedLine *speed_find(uintptr_t at) {
    size_t a = 0, z = (size_t)(speed_places_end - speed_places);
    if (!z || at < speed_places[0].start) return NULL;
    while (z - a > 1) {
        size_t m = a + (z - a) / 2;
        if (speed_places[m].start <= at) a = m;
        else z = m;
    }
    return speed_places[a].line ? &speed->line[speed_places[a].line - 1] : NULL;
}
// The line of the user that is running, or that waits for the end of what is running.
__attribute__((no_sanitize("address", "undefined")))
static SpeedLine *speed_line(uintptr_t at, uintptr_t back, uintptr_t frame, uintptr_t top, uintptr_t base) {
    SpeedLine *l = speed_find(at);
    if (!l && back) l = speed_find(back - 1);
    for (uintptr_t f = frame; !l && f >= top && f + 16 <= base && !(f & 7);) {
        l = speed_find(((uintptr_t *)f)[1] - 1);
        uintptr_t next = *(uintptr_t *)f;
        if (next <= f) break;
        f = next;
    }
    // the C library doesn't always say who called it, but its caller is on the stack
    for (uintptr_t *p = (uintptr_t *)((top + 7) & ~(uintptr_t)7); !l && (uintptr_t)(p + 1) <= base; p++) l = speed_find(*p - 1);
    return l;
}
#define SPEED_ADD(place, n) __atomic_fetch_add(&(place), n, __ATOMIC_RELAXED)
static void speed_note(int number, int what, uint64_t n) { SPEED_ADD(speed->cores[number < SPEED_CORES ? number : SPEED_CORES - 1][what], n); }
// `weight`: about a microsecond of work for each 1.
static void speed_sample(SpeedCore *c, uint64_t weight, uintptr_t at, uintptr_t back, uintptr_t frame, uintptr_t top) {
    SPEED_ADD(speed->samples, weight);
    speed_note(c ? c->number : SPEED_CORES, SPEED_WORK, weight);
    uintptr_t base = c && c->base ? (uintptr_t)*c->base : 0;
    if (c && c->doing == SPEED_CLEANING) {
        SPEED_ADD(speed->cleaning, weight);
        return;
    }
    SpeedLine *l = c && c->helps ? c->helps : top < base ? speed_line(at, back, frame, top, base) : NULL;
    if (!l) {
        SPEED_ADD(speed->other, weight);
        return;
    }
    SPEED_ADD(l->samples, weight);
    SPEED_ADD(l->image, weight);
    if (c->doing < 3) SPEED_ADD(l->doing[c->doing], weight);
}

#ifdef __linux__
// The system sends a signal to the core that works. A sleeping program is never woken up.
static pthread_key_t speed_key; // unlike a TLS variable, a thread that we don't know can look at it
static void speed_signal(int number, siginfo_t *info, void *context) {
    (void)number, (void)info;
    int before = errno;
    mcontext_t *m = &((ucontext_t *)context)->uc_mcontext;
    SpeedCore *c = pthread_getspecific(speed_key);
    speed_note(c ? c->number : SPEED_CORES, SPEED_SEEN, 1);
#ifdef __aarch64__
    speed_sample(c, 1000, m->pc, m->regs[30], m->regs[29], m->sp);
#else
    speed_sample(c, 1000, (uintptr_t)m->gregs[REG_RIP], 0, (uintptr_t)m->gregs[REG_RBP], (uintptr_t)m->gregs[REG_RSP]);
#endif
    speed->processor = (double)clock() / CLOCKS_PER_SEC;
    errno = before;
}
static int speed_core_count;
static void speed_join(SpeedCore *c) {
    c->number = __atomic_fetch_add(&speed_core_count, 1, __ATOMIC_RELAXED);
    speed_mine = c;
    pthread_setspecific(speed_key, c);
}
#else
// A thread stops each core that works for an instant, and looks at it. It is often late when the
// computer is busy, so what counts is the work that the core did since the last time, not the clock.
static SpeedCore *speed_cores[256];
static int speed_core_count;
#ifdef __APPLE__
static int speed_used(thread_t t, uint64_t *used) { // does it work now?
    thread_basic_info_data_t about;
    mach_msg_type_number_t size = THREAD_BASIC_INFO_COUNT;
    if (thread_info(t, THREAD_BASIC_INFO, (thread_info_t)&about, &size)) return 0;
    *used = (uint64_t)(about.user_time.seconds + about.system_time.seconds) * 1000000 + (uint64_t)(about.user_time.microseconds + about.system_time.microseconds);
    return about.run_state == TH_STATE_RUNNING;
}
#endif
#ifdef _WIN32
static DWORD WINAPI speed_look(void *arg) {
    timeBeginPeriod(1);
#else
static void *speed_look(void *arg) {
#endif
    (void)arg;
    for (;;) {
#ifdef _WIN32
        Sleep(1);
        FILETIME t[4];
        if (GetProcessTimes(GetCurrentProcess(), &t[0], &t[1], &t[2], &t[3]))
            speed->processor = (double)(((uint64_t)t[2].dwHighDateTime + t[3].dwHighDateTime) << 32) / 1e7 + ((double)t[2].dwLowDateTime + t[3].dwLowDateTime) / 1e7;
#else
        usleep(1000);
        speed->processor = (double)clock() / CLOCKS_PER_SEC;
#endif
        int n = __atomic_load_n(&speed_core_count, __ATOMIC_ACQUIRE);
        for (int i = 0; i < n && i < 256; i++) {
            SpeedCore *c = __atomic_load_n(&speed_cores[i], __ATOMIC_ACQUIRE);
            if (!c) continue;
            speed_note(i, SPEED_SEEN, 1);
#ifdef _WIN32
            ULONG64 cycles;
            if (!QueryThreadCycleTime(c->thread, &cycles)) {
                speed_note(i, SPEED_REFUSED, 1);
                continue;
            }
            if (cycles - c->cycles < 100000) { // it was waiting
                speed_note(i, SPEED_WAITING, 1);
                continue;
            }
            uint64_t weight = (cycles - c->cycles) / 2500;
            c->cycles = cycles;
            if (c->helps) {
                speed_sample(c, weight, 0, 0, 0, 0);
                continue;
            }
            CONTEXT x = {.ContextFlags = CONTEXT_CONTROL | CONTEXT_INTEGER};
            if (SuspendThread(c->thread) == (DWORD)-1) {
                speed_note(i, SPEED_REFUSED, 1);
                continue;
            }
            if (GetThreadContext(c->thread, &x)) speed_sample(c, weight, x.Rip, 0, 0, x.Rsp); // a frame there doesn't say who called
            else speed_note(i, SPEED_REFUSED, 1);
            ResumeThread(c->thread);
#else
            uint64_t used, weight;
            mach_msg_type_number_t size;
            if (!speed_used(c->thread, &used)) {
                speed_note(i, SPEED_WAITING, 1);
                continue;
            }
            weight = used - c->used;
            c->used = used;
            if (c->helps) {
                speed_sample(c, weight, 0, 0, 0, 0);
                continue;
            }
            if (thread_suspend(c->thread)) {
                speed_note(i, SPEED_REFUSED, 1);
                continue;
            }
#ifdef __aarch64__
            arm_thread_state64_t x;
            size = ARM_THREAD_STATE64_COUNT;
            if (!thread_get_state(c->thread, ARM_THREAD_STATE64, (thread_state_t)&x, &size)) speed_sample(c, weight, x.__pc, x.__lr, x.__fp, x.__sp);
#else
            x86_thread_state64_t x;
            size = x86_THREAD_STATE64_COUNT;
            if (!thread_get_state(c->thread, x86_THREAD_STATE64, (thread_state_t)&x, &size)) speed_sample(c, weight, x.__rip, 0, x.__rbp, x.__rsp);
#endif
            thread_resume(c->thread);
#endif
        }
    }
}
static void speed_join(SpeedCore *c) {
    speed_mine = c;
#ifdef _WIN32
    if (!DuplicateHandle(GetCurrentProcess(), GetCurrentThread(), GetCurrentProcess(), &c->thread, 0, FALSE, DUPLICATE_SAME_ACCESS)) return;
    ULONG64 cycles = 0; // the start of the program is not work of its lines
    QueryThreadCycleTime(c->thread, &cycles);
    c->cycles = cycles;
#else
    c->thread = mach_thread_self();
    speed_used(c->thread, &c->used); // the start of the program is not work of its lines
#endif
    int i = c->number = __atomic_fetch_add(&speed_core_count, 1, __ATOMIC_ACQ_REL);
    if (i < 256) __atomic_store_n(&speed_cores[i], c, __ATOMIC_RELEASE);
}
#endif
static void speed_thread(void) { // each core that runs the program says that it is there
    speed_core.base = &stack_base;
    if (speed) speed_join(&speed_core);
}

// The threads that paint the bands of an image only help: their work is for the line that waits for them.
static SpeedLine *speed_giver;
static __attribute__((noinline)) void speed_give(void) {
    uintptr_t frame = (uintptr_t)__builtin_frame_address(0);
    if (speed) __atomic_store_n(&speed_giver, speed_line(0, 0, frame, frame, (uintptr_t)*speed_core.base), __ATOMIC_RELEASE);
}
static void speed_help(void) {
    if (!speed || speed_mine == &speed_core) return; // the program itself takes its part
    if (!speed_mine) { // never freed: the system can end this thread while somebody looks at it
        SpeedCore *c = calloc(1, sizeof *c);
        if (!c) return;
        c->doing = SPEED_NOTHING;
        c->helps = __atomic_load_n(&speed_giver, __ATOMIC_ACQUIRE);
        speed_join(c);
    }
    speed_mine->helps = __atomic_load_n(&speed_giver, __ATOMIC_ACQUIRE);
}
#define SPEED_GIVE() speed_give()
#define SPEED_HELP() speed_help()

static int speed_order(const void *a, const void *b) {
    uint64_t x = ((const SpeedPlace *)a)->start, y = ((const SpeedPlace *)b)->start;
    return (x > y) - (x < y);
}
static void speed_start(void) {
    // COLIBRI_SPEED is a file of the right size, made by `coli`
    size_t n = (size_t)(speed_lines_end - speed_lines);
    if (n > SPEED_MOST) return;
#ifdef _WIN32
    wchar_t w[1024];
    DWORD len = GetEnvironmentVariableW(L"COLIBRI_SPEED", w, 1024);
    if (!len || len >= 1024) return;
    HANDLE f = CreateFileW(w, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, 0, NULL);
    HANDLE m = f == INVALID_HANDLE_VALUE ? NULL : CreateFileMappingW(f, NULL, PAGE_READWRITE, 0, 0, NULL);
    speed = m ? MapViewOfFile(m, FILE_MAP_ALL_ACCESS, 0, 0, 0) : NULL;
    if (!speed) return;
#else
    const char *name = getenv("COLIBRI_SPEED");
    int f = name ? open(name, O_RDWR | O_CLOEXEC) : -1;
    void *p = f < 0 ? MAP_FAILED : mmap(NULL, sizeof *speed + SPEED_MOST * sizeof(SpeedLine), PROT_READ | PROT_WRITE, MAP_SHARED, f, 0);
    if (f >= 0) close(f);
    if (p == MAP_FAILED) return;
    speed = p;
#endif
    speed->lines = n;
    for (size_t i = 0; i < n; i++) speed->line[i].line = speed_lines[i];
    qsort(speed_places, (size_t)(speed_places_end - speed_places), sizeof *speed_places, speed_order);
#ifdef __linux__
    if (pthread_key_create(&speed_key, NULL)) return;
    speed_thread();
    struct sigaction a = {.sa_sigaction = speed_signal, .sa_flags = SA_SIGINFO | SA_RESTART};
    sigaction(SIGPROF, &a, NULL);
    struct itimerval t = {{0, 1000}, {0, 1000}};
    setitimer(ITIMER_PROF, &t, NULL);
#elif defined _WIN32
    speed_thread();
    CloseHandle(CreateThread(NULL, 0, speed_look, NULL, 0, NULL));
#else
    speed_thread();
    pthread_t t;
    if (!pthread_create(&t, NULL, speed_look, NULL)) pthread_detach(t);
#endif
}

// Memory: one place out of 128 KB on average. The distance changes each time, or a loop that always
// makes the same things could always show the same line.
static __attribute__((noinline)) void speed_memory(void) {
    int64_t made = speed_step - speed_left;
    static TLS uint32_t dice = 1;
    dice = dice * 1664525u + 1013904223u;
    speed_left = speed_step = 1024 + (dice >> 14);
    uintptr_t frame = (uintptr_t)__builtin_frame_address(0);
    SpeedLine *l = speed && speed_core.base ? speed_line(0, 0, frame, frame, (uintptr_t)*speed_core.base) : NULL;
    if (l) SPEED_ADD(l->bytes, (uint64_t)made);
}
#define SPEED_MEMORY(n) if (unlikely((speed_left -= (int64_t)(n)) < 0)) speed_memory()

// What a slow line is doing.
static void speed_done(int *before) { speed_core.doing = *before; }
INLINE int speed_doing(int what) {
    int before = speed_core.doing;
    speed_core.doing = what;
    if (what == SPEED_CLEANING && speed) SPEED_ADD(speed->cleaned, 1);
    return before;
}
#define SPEED_DOING(what, size) __attribute__((cleanup(speed_done))) int speed_before = speed_doing((size) >= SPEED_LONG ? what : speed_core.doing)

// The images of a window: the time from one to the next, without the pause between them.
static double speed_since;
static void speed_image(int starts) {
    if (!speed) return;
    double now = speed_clock();
    SpeedLine *most = NULL;
    for (uint64_t i = 0; i < speed->lines; i++) {
        SpeedLine *l = &speed->line[i];
        if (!starts && l->image && (!most || l->image > most->image)) most = l;
        else if (starts) l->image = 0;
    }
    if (starts) {
        speed_since = now;
        return;
    }
    if (!speed_since) return; // before the first one, the program was getting ready
    double took = now - speed_since;
    speed->images++;
    speed->work += took;
    for (int i = 0; i < 3; i++) {
        if (took <= speed->slow[i][0]) continue;
        memmove(speed->slow[i + 1], speed->slow[i], (size_t)(2 - i) * sizeof *speed->slow);
        speed->slow[i][0] = took;
        speed->slow[i][1] = (double)speed->images;
        speed->slow[i][2] = most ? (double)most->line : 0;
        break;
    }
}
#define SPEED_IMAGE(starts) speed_image(starts)

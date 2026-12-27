// ---------------------------------------------------------------- store (comes after json.c)
// The file is a text: one line for each change, only added at the end.
//   colibri store 1
//   1c291ca3 = "zoe" 120          the value of a name (as JSON)
//   5d3a90c1 + "log" "hello"      one more item in a list
//   0b8f5c4e - "zoe"              the name is gone
//   7a1e2d10 . 57                 the first 57 bytes are surely on the disk
// Each line starts with a checksum of the rest. When most of the lines are old news, a new file is
// written next to this one and takes its place at once.
#ifdef _WIN32
typedef HANDLE Disk;
#define NO_DISK INVALID_HANDLE_VALUE
static SRWLOCK store_door = SRWLOCK_INIT;
static CONDITION_VARIABLE store_news = CONDITION_VARIABLE_INIT;
#define store_lock() AcquireSRWLockExclusive(&store_door)
#define store_unlock() ReleaseSRWLockExclusive(&store_door)
#define store_wait() SleepConditionVariableSRW(&store_news, &store_door, INFINITE, 0)
#define store_tell() WakeAllConditionVariable(&store_news)
#else
#include <fcntl.h>
#include <pthread.h>
#ifdef __wasm__
#define flock(f, how) 0 // nobody else can open the files of a page
#else
#include <sys/file.h>
#endif
typedef int Disk;
#define NO_DISK (-1)
static pthread_mutex_t store_door = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t store_news = PTHREAD_COND_INITIALIZER;
#define store_lock() pthread_mutex_lock(&store_door)
#define store_unlock() pthread_mutex_unlock(&store_door)
#define store_wait() pthread_cond_wait(&store_news, &store_door)
#define store_tell() pthread_cond_broadcast(&store_news)
#endif
#define STORE_START "colibri store 1\n"
#define STORE_START_LEN ((int64_t)sizeof STORE_START - 1)

typedef struct {
    Disk f;          // NO_DISK: closed
    PathChar *path;  // the real one, without links
    char name[256];  // for the errors
    int64_t size, live, clean_at; // live: about what a new file would need
    int64_t sure, told;           // up to where it is on the disk, and what the file says about it
    uint8_t dirty, busy;          // busy: the other thread is using f
    uint8_t changed;              // since it was opened
    int bad;                      // why the disk refused to keep it
    int64_t serial;               // so that an old, closed store never means a new one
} Store;
static Store *stores;
static int store_count;

// ---- the disk
#ifdef _WIN32
static Disk disk_open(const PathChar *p, int fresh) {
    return CreateFileW(p, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, fresh ? CREATE_ALWAYS : OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
}
static void disk_close(Disk f) { CloseHandle(f); }
static int disk_lock(Disk f) { // 1: done, 0: somebody else has it
    OVERLAPPED at = {.Offset = 0, .OffsetHigh = 0x40000000}; // far after the end: others can still read and copy the file
    return LockFileEx(f, LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY, 0, 1, 0, &at) != 0;
}
static int disk_write(Disk f, const char *p, size_t n, int64_t at) {
    while (n) {
        OVERLAPPED o = {.Offset = (DWORD)at, .OffsetHigh = (DWORD)((uint64_t)at >> 32)};
        DWORD did;
        if (!WriteFile(f, p, n > 1 << 24 ? 1 << 24 : (DWORD)n, &did, &o) || !did) return 0;
        p += did;
        n -= did;
        at += did;
    }
    return 1;
}
static int64_t disk_read(Disk f, char *p, size_t n, int64_t at) {
    OVERLAPPED o = {.Offset = (DWORD)at, .OffsetHigh = (DWORD)((uint64_t)at >> 32)};
    DWORD got;
    if (ReadFile(f, p, n > 1 << 24 ? 1 << 24 : (DWORD)n, &got, &o)) return got;
    return GetLastError() == ERROR_HANDLE_EOF ? 0 : -1;
}
static int disk_cut(Disk f, int64_t size) {
    FILE_END_OF_FILE_INFO i;
    i.EndOfFile.QuadPart = size;
    return SetFileInformationByHandle(f, FileEndOfFileInfo, &i, sizeof i) != 0;
}
static int disk_sync(Disk f) { return FlushFileBuffers(f) != 0; }
static int disk_same(Disk a, Disk b) {
    BY_HANDLE_FILE_INFORMATION x, y;
    return GetFileInformationByHandle(a, &x) && GetFileInformationByHandle(b, &y) && x.dwVolumeSerialNumber == y.dwVolumeSerialNumber && x.nFileIndexHigh == y.nFileIndexHigh && x.nFileIndexLow == y.nFileIndexLow;
}
static PathChar *disk_name(Disk f, PathChar *p) { // p is freed, or given back
    DWORD n = GetFinalPathNameByHandleW(f, NULL, 0, 0);
    PathChar *r = n ? calloc((size_t)n + 1, sizeof *r) : NULL;
    if (r && GetFinalPathNameByHandleW(f, r, n + 1, 0) <= n) {
        free(p);
        return r;
    }
    free(r);
    return p;
}
static PathChar *disk_beside(const PathChar *p, const char *end) {
    size_t n = wcslen(p), k = strlen(end);
    PathChar *r = calloc(n + k + 1, sizeof *r);
    if (!r) out_of_memory();
    memcpy(r, p, n * sizeof *r);
    for (size_t i = 0; i < k; i++) r[n + i] = (PathChar)end[i];
    return r;
}
static void disk_delete(const PathChar *p) { DeleteFileW(p); }
static int disk_there(const PathChar *p) { return GetFileAttributesW(p) != INVALID_FILE_ATTRIBUTES; }
static int disk_fails(void) { return (int)GetLastError(); }
static void disk_blame(int code) { SetLastError((DWORD)code); }
static const char *disk_why(int code) {
    static char b[200];
    b[0] = 0;
    FormatMessageA(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, NULL, (DWORD)code, MAKELANGID(LANG_ENGLISH, SUBLANG_DEFAULT), b, sizeof b, NULL);
    b[strcspn(b, "\r\n")] = 0;
    return b;
}
#else
static Disk disk_open(const PathChar *p, int fresh) { return open(p, O_RDWR | O_CREAT | O_CLOEXEC | O_NOCTTY | O_NONBLOCK | (fresh ? O_TRUNC | O_NOFOLLOW : 0), 0666); }
static void disk_close(Disk f) { close(f); }
static int disk_lock(Disk f) { return !flock(f, LOCK_EX | LOCK_NB); }
static int disk_write(Disk f, const char *p, size_t n, int64_t at) {
    while (n) {
        ssize_t did = pwrite(f, p, n > 1 << 30 ? 1 << 30 : n, (off_t)at);
        if (did < 0 && errno == EINTR) continue;
        if (did <= 0) return 0;
        p += did;
        n -= (size_t)did;
        at += did;
    }
    return 1;
}
static int64_t disk_read(Disk f, char *p, size_t n, int64_t at) {
    ssize_t got;
    do got = pread(f, p, n > 1 << 30 ? 1 << 30 : n, (off_t)at);
    while (got < 0 && errno == EINTR);
    return got;
}
static int disk_cut(Disk f, int64_t size) { return !ftruncate(f, (off_t)size); }
static int disk_sync(Disk f) {
#ifdef F_FULLFSYNC
    if (!fcntl(f, F_FULLFSYNC)) return 1; // on a Mac, fsync alone stays in the memory of the disk
#endif
    return !fsync(f);
}
static int disk_same(Disk a, Disk b) {
    struct stat x, y;
    return !fstat(a, &x) && !fstat(b, &y) && x.st_dev == y.st_dev && x.st_ino == y.st_ino;
}
static PathChar *disk_name(Disk f, PathChar *p) {
    (void)f;
    char *r = realpath(p, NULL);
    if (!r) return p;
    free(p);
    return r;
}
static PathChar *disk_beside(const PathChar *p, const char *end) {
    size_t n = strlen(p), k = strlen(end) + 1;
    char *r = malloc(n + k);
    if (!r) out_of_memory();
    memcpy(r, p, n);
    memcpy(r + n, end, k);
    return r;
}
static void disk_delete(const PathChar *p) { unlink(p); }
static int disk_there(const PathChar *p) { return !access(p, F_OK); }
static int disk_fails(void) { return errno; }
static void disk_blame(int code) { errno = code; }
static const char *disk_why(int code) { return strerror(code); }
#endif

// ---- the thread that asks the disk to really keep what was written, at most 20 times per second.
// It never touches the memory of the program.
static void store_syncer(void) {
    store_lock();
    for (;;) {
        int i = 0;
        while (i < store_count && !stores[i].dirty) i++;
        if (i == store_count) {
            store_wait();
            continue;
        }
        store_unlock();
#ifdef _WIN32
        Sleep(50);
#else
        struct timespec wait = {0, 50000000};
        nanosleep(&wait, NULL);
#endif
        store_lock();
        for (i = 0; i < store_count; i++) {
            if (!stores[i].dirty) continue;
            Disk f = stores[i].f;
            int64_t size = stores[i].size;
            stores[i].dirty = 0;
            stores[i].busy = 1;
            store_unlock();
            int fine = disk_sync(f), why = fine ? 0 : disk_fails();
            store_lock();
            stores[i].busy = 0;
            if (fine) stores[i].sure = size;
            else stores[i].bad = why;
            store_tell();
        }
    }
}
#ifdef _WIN32
static DWORD WINAPI store_thread(void *p) {
    (void)p;
    store_syncer();
    return 0;
}
#else
static void *store_thread(void *p) {
    store_syncer();
    return p;
}
#endif
static void store_calm(Store *s) { // with the door locked: until the thread doesn't use s
    while (s->busy) store_wait();
    s->dirty = 0;
}

// ---- lines
static uint32_t store_sum(const char *p, size_t n) { // CRC-32, 8 bytes at a time
    static uint32_t t[8][256];
    if (!t[0][1]) {
        for (uint32_t i = 0; i < 256; i++) {
            uint32_t c = i;
            for (int k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320u ^ (c >> 1) : c >> 1;
            t[0][i] = c;
        }
        for (int i = 0; i < 256; i++)
            for (int k = 1; k < 8; k++) t[k][i] = t[0][t[k - 1][i] & 255] ^ (t[k - 1][i] >> 8);
    }
    uint32_t c = ~0u, a, b;
    for (; n >= 8; p += 8, n -= 8) {
        memcpy(&a, p, 4);
        memcpy(&b, p + 4, 4);
        a ^= c;
        c = t[7][a & 255] ^ t[6][(a >> 8) & 255] ^ t[5][(a >> 16) & 255] ^ t[4][a >> 24] ^ t[3][b & 255] ^ t[2][(b >> 8) & 255] ^ t[1][(b >> 16) & 255] ^ t[0][b >> 24];
    }
    while (n--) c = t[0][(c ^ (unsigned char)*p++) & 255] ^ (c >> 8);
    return ~c;
}
static void store_quote(Show *s, Text *t) {
    void *p = t;
    json_put(s, &p, &T_TEXT, 0, 0);
}
static size_t store_begin(Show *s, char what) {
    size_t at = s->len;
    SH(s, "00000000 ");
    sh(s, &what, 1);
    SH(s, " ");
    return at;
}
static void store_end(Show *s, size_t at) {
    uint32_t c = store_sum(s->p + at + 9, s->len - at - 9);
    for (int i = 0; i < 8; i++) s->p[at + (size_t)i] = "0123456789abcdef"[(c >> (28 - 4 * i)) & 15];
    SH(s, "\n");
}
static int store_right(const char *p, size_t n) { // is this line, without its end, as it was written?
    if (n < 10 || p[8] != ' ') return 0;
    uint32_t c = store_sum(p + 9, n - 9);
    for (int i = 0; i < 8; i++)
        if (p[i] != "0123456789abcdef"[(c >> (28 - 4 * i)) & 15]) return 0;
    if (p[9] == '.') return 1;
    // can it be read? Somebody may have made this file to do harm
    if (n < 13 || !strchr("=+-", p[9]) || p[10] != ' ' || p[11] != '"') return 0;
    size_t i = 12;
    for (; i < n && p[i] != '"'; i++) {
        if ((unsigned char)p[i] < 32) return 0;
        if (p[i] != '\\') continue;
        if (++i == n || !p[i] || !strchr("\"\\/bfnrtu", p[i])) return 0;
        for (int k = p[i] == 'u' ? 4 : 0; k; k--)
            if (++i == n || !p[i] || !strchr("0123456789abcdefABCDEF", p[i])) return 0;
    }
    if (i == n) return 0;
    i += 2; // the value
    return p[9] == '-' || (i < n && p[i - 1] == ' ' && (p[i] != '[' || (i + 1 < n && p[n - 1] == ']')));
}
// In the memory, the JSON of a list has no ] at its end, so that adding to it is quick.
#define STORE_COST(k, v) ((k)->len + (v)->len + 16)

static void store_apply(Store *s, Map *m, const char *p, size_t n) { // a correct line, after its checksum
    if (n < 5 || p[0] == '.') return;
    size_t q = 3; // the end of the name
    int plain = 1;
    while (q < n && p[q] != '"') {
        if (p[q] == '\\') plain = 0, q++;
        q++;
    }
    if (q >= n) return;
    Text *name;
    if (plain) name = t_new(p + 3, q - 3);
    else {
        Text all = {(int64_t)n, -1, p, NULL};
        Cut c = {&all, p + 2, p + q + 1, lP_new(1), {0}, 0, 0};
        json_string(&c, 's');
        name = c.out->data[0];
        name = t_new(name->data + 1, (size_t)name->len - 1);
        free(c.s.p);
    }
    Val k = {.p = name};
    Entry *e = map_look(m, k, 1);
    Text *old = e ? e->val.p : NULL, *now = NULL;
    q = q + 2 < n ? q + 2 : n;
    if (p[0] == '-') {
        if (old) map_remove(m, k, 1);
    } else {
        if (p[0] == '+') {
            now = old && old->len && old->data[0] == '[' ? old : t_new("[", 1);
            if (now->len > 1) now = t_concat(now, t_new(", ", 2));
            now = t_concat(now, t_new(p + q, n - q));
        } else now = t_new(p + q, n - q - (p[q] == '[')); // without the last ]
        map_put(m, k, 1)->p = now;
    }
    s->live += (now ? STORE_COST(name, now) : 0) - (old ? STORE_COST(name, old) : 0);
}

// ---- changes
static Store *store_find(int64_t i) { // NULL: it was closed, or never opened
    int64_t at = i & 0xFFFFF;
    return at < store_count && stores[at].f != NO_DISK && stores[at].serial == i >> 20 ? &stores[at] : NULL;
}
static Store *store_get(int64_t i, int line) {
    Store *s = store_find(i);
    if (!s) fail(line, i < 0 ? "this store is not open: use store.open(\"scores.db\")" : "this store was closed");
    return s;
}
static void store_put(Show *s, Text *name, Text *now) { // the line that gives everything under a name
    size_t at = store_begin(s, '=');
    store_quote(s, name);
    SH(s, " ");
    sh(s, now->data, (size_t)now->len);
    if (now->len && now->data[0] == '[') SH(s, "]");
    store_end(s, at);
}
// Writes everything again in a new file, that takes the place of the old one. 0 if it was not possible.
static int store_clean(Store *s, Map *m) {
    PathChar *path = disk_beside(s->path, ".new");
    Disk f = disk_open(path, 1);
    Show b = {0};
    int64_t size = 0;
    int fine = f != NO_DISK && disk_lock(f);
#ifndef _WIN32
    struct stat st;
    if (fine && !fstat(s->f, &st)) fchmod(f, st.st_mode & 0777);
#endif
    SH(&b, STORE_START);
    for (int64_t i = 0; i < m->used && fine; i++) {
        if (m->items[i].live) store_put(&b, m->items[i].key.p, m->items[i].val.p);
        if (b.len < 1 << 20) continue;
        fine = disk_write(f, b.p, b.len, size);
        size += (int64_t)b.len;
        b.len = 0;
    }
    fine = fine && disk_write(f, b.p, b.len, size) && disk_sync(f);
    size += (int64_t)b.len;
    int why = disk_fails();
    free(b.p);
    if (fine) {
        store_lock();
        store_calm(s);
#ifdef _WIN32
        disk_close(s->f); // an open file can't be replaced here
        for (int i = 0; i < 50; i++) { // an antivirus may be looking at it
            fine = MoveFileExW(path, s->path, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) != 0;
            if (fine) break;
            Sleep(20);
        }
        if (fine) s->f = f;
        else {
            s->f = disk_open(s->path, 0);
            if (s->f != NO_DISK && !disk_lock(s->f)) {
                disk_close(s->f);
                s->f = NO_DISK; // another program took it: this store is closed
            }
        }
#else
        fine = !rename(path, s->path);
        if (fine) {
            disk_close(s->f);
            s->f = f;
            char *end = strrchr(path, '/');
            end[end == path] = 0;
            int folder = open(path, O_RDONLY | O_CLOEXEC); // the new name must reach the disk too
            if (folder >= 0) fsync(folder), close(folder);
        }
#endif
        why = disk_fails();
        if (fine) s->size = s->sure = size, s->told = 0, s->changed = 1;
        else s->dirty = s->f != NO_DISK, store_tell();
        store_unlock();
    }
    if (!fine) {
        if (f != NO_DISK) disk_close(f);
        disk_delete(path);
    }
    free(path);
    s->clean_at = s->size * 2 > 1 << 20 ? s->size * 2 : 1 << 20;
    disk_blame(why);
    return fine;
}
static void store_mark(Store *s, Show *b) { // says up to where the disk has surely everything
    if (s->sure == s->told) return;
    size_t at = store_begin(b, '.');
    char n[24];
    sh(b, n, fmt_int(n, s->sure));
    store_end(b, at);
    s->told = s->sure;
}
static void store_line(Store *s, Map *m, Show *change, int line) { // adds a line to the file, then to the memory
    Show b = {0};
    int why = 0;
    store_lock();
    int bad = s->bad;
    s->bad = 0;
    store_unlock();
    if (bad && !store_clean(s, m)) why = bad; // what the disk lost is still in the memory
    store_lock();
    if (!why) {
        store_mark(s, &b);
        sh(&b, change->p, change->len);
        if (!disk_write(s->f, b.p, b.len, s->size)) {
            why = disk_fails();
            s->told = 0;
            disk_cut(s->f, s->size);
        } else {
            s->size += (int64_t)b.len;
            if (!s->dirty) store_tell();
            s->dirty = s->changed = 1;
        }
    }
    store_unlock();
    free(b.p);
    if (why) {
        free(change->p);
        fail(line, "can't save in the file \"%s\" (%s)", s->name, disk_why(why));
    }
    store_apply(s, m, change->p + 9, change->len - 10);
    free(change->p);
    if (s->size > s->clean_at && s->size > s->live * 3) store_clean(s, m);
}
static void store_change(int64_t i, Val values, const Type *t, Text *what, Text *name, Val v, const Type *kind, int line) {
    (void)t;
    Store *s = store_get(i, line);
    Map *m = values.p;
    char w = what->data[0];
    Entry *e = map_look(m, (Val){.p = name}, 1);
    if (w == '-' && !e) return;
    if (w == '+' && e && ((Text *)e->val.p)->data[0] != '[')
        fail(line, "\"%.*s\" is not a list in \"%s\", so nothing can be added to it", (int)(name->len > 60 ? 60 : name->len), name->data, s->name);
    Show b = {0};
    size_t at = store_begin(&b, w);
    store_quote(&b, name);
    if (w != '-') {
        SH(&b, " ");
        json_lost = 0;
        uint8_t yes = (uint8_t)v.i;
        json_put(&b, kind->kind == K_BOOL ? (void *)&yes : (void *)&v, kind, 0, line);
        if (json_lost) {
            free(b.p);
            fail(line, "this can't be saved: a number in it is infinite, or not a number");
        }
    }
    store_end(&b, at);
    store_line(s, m, &b, line);
}

// ---- opening
static void store_finish(Store *s) {
    if (s->f == NO_DISK) return;
    store_lock();
    store_calm(s);
    if (s->changed && (s->sure == s->size || disk_sync(s->f))) {
        Show b = {0};
        s->sure = s->size;
        store_mark(s, &b);
        disk_write(s->f, b.p, b.len, s->size);
        free(b.p);
    }
    disk_close(s->f);
    s->f = NO_DISK;
    free(s->path);
    s->path = NULL;
    store_unlock();
}
static void store_finish_all(void) {
    for (int i = 0; i < store_count; i++) store_finish(&stores[i]);
}
static void store_close(int64_t i, int line) {
    (void)line;
    Store *s = store_find(i);
    if (s) store_finish(s);
}
static int64_t store_open(Text *file, Val values, const Type *t, uint8_t repair, int line) {
    (void)t;
    Store s = {.f = NO_DISK, .clean_at = 1 << 20};
    snprintf(s.name, sizeof s.name, "%.*s", (int)(file->len > 200 ? 200 : file->len), file->data);
    if (!file->len || memchr(file->data, 0, (size_t)file->len)) fail(line, "\"%s\" can't be the name of a file", s.name);
    if (repair && path_kind(file) != 1) fail(line, "there is no file \"%s\"", s.name);
    s.path = sys_path(file);
    for (int tries = 0;; tries++) {
        s.f = disk_open(s.path, 0);
        const char *why = s.f == NO_DISK ? disk_why(disk_fails()) : NULL;
        if (why) {
            free(s.path);
            fail(line, "can't open the file \"%s\" (%s)", s.name, why);
        }
        for (int i = 0; i < store_count; i++) {
            if (stores[i].f == NO_DISK || !disk_same(stores[i].f, s.f)) continue;
            disk_close(s.f);
            free(s.path);
            fail(line, "\"%s\" is already open in this program", s.name);
        }
        int mine = disk_lock(s.f);
        if (mine) { // is it still the file with this name? The other program may have just replaced it
            Disk again = disk_open(s.path, 0);
            int same = again != NO_DISK && disk_same(again, s.f);
            if (again != NO_DISK) disk_close(again);
            if (same) break;
        }
        disk_close(s.f);
        if (tries < 25) { // a program that was just stopped needs an instant to leave
            wait_seconds(0.02);
            continue;
        }
        free(s.path);
        fail(line, "another program is using \"%s\": close it first", s.name);
    }
    s.path = disk_name(s.f, s.path);

    char *b = NULL;
    int64_t cap = 0, got;
    for (;;) {
        if (s.size == cap) {
            cap = cap ? cap * 2 : 65536;
            b = realloc(b, (size_t)cap);
            if (!b) out_of_memory();
        }
        got = disk_read(s.f, b + s.size, (size_t)(cap - s.size), s.size);
        if (got <= 0) break;
        s.size += got;
    }
    const char *wrong = got < 0 ? disk_why(disk_fails()) : NULL;
    // First look at the lines: which ones are as they were written?
    int64_t n = s.size, good = 0, bad = 0, first_bad = -1, sure = 0, start = STORE_START_LEN;
    int head = n >= start && !memcmp(b, STORE_START, (size_t)start), interrupted = 0;
    static const char nothing[sizeof STORE_START];
    int fresh = n <= start && !head && (!memcmp(b, STORE_START, (size_t)n) || !memcmp(b, nothing, (size_t)n)); // stopped while it was born
    for (int64_t p = head ? start : 0; p < n && !fresh && !wrong;) {
        const char *q = memchr(b + p, '\n', (size_t)(n - p));
        int64_t end = q ? q - b : n;
        if (store_right(b + p, (size_t)(end - p))) {
            good++;
            if (b[p + 9] == '.') {
                int64_t x = 0;
                for (int64_t i = p + 11; i < end && x < n && b[i] >= '0' && b[i] <= '9'; i++) x = x * 10 + (b[i] - '0');
                if (x > sure) sure = x;
            }
        } else {
            bad++;
            if (first_bad < 0) first_bad = p, interrupted = !q || memchr(b + p, 0, (size_t)(end - p));
        }
        p = end + 1;
    }
    char say[600] = "";
    if (wrong) snprintf(say, sizeof say, "can't read the file \"%s\" (%s)", s.name, wrong);
    else if (!fresh && !head && !good) snprintf(say, sizeof say, "\"%s\" is not a file made by `store`: choose another name", s.name);
    else if (first_bad >= sure && interrupted && head) bad = 0; // the computer stopped in the middle of the last lines
    else if ((bad || (!fresh && !head)) && !repair)
        snprintf(say, sizeof say, "the file \"%s\" is damaged: %lld of its %lld lines can't be read. To keep the rest: store.repair(\"%s\")", s.name, (long long)(bad + !head), (long long)(good + bad + !head), s.name);
    if (say[0]) {
        disk_close(s.f);
        free(s.path);
        free(b);
        fail(line, "%s", say);
    }
    int damaged = bad || (!fresh && !head);
    if (fresh) n = 0;
    else if (!bad && first_bad >= 0) n = first_bad;
    Map *m = values.p;
    for (int64_t p = head ? start : 0; p < n;) {
        const char *q = memchr(b + p, '\n', (size_t)(n - p));
        int64_t end = q ? q - b : n;
        if (!damaged || store_right(b + p, (size_t)(end - p))) store_apply(&s, m, b + p + 9, (size_t)(end - p - 9));
        p = end + 1;
    }
    int fine = 1;
    if (damaged) { // the damaged file stays next to the new one
        PathChar *path = NULL;
        for (int i = 1; !path || disk_there(path); i++) {
            char end[24];
            free(path);
            if (i == 1) snprintf(end, sizeof end, ".damaged");
            else snprintf(end, sizeof end, ".damaged%d", i);
            path = disk_beside(s.path, end);
        }
        Disk f = disk_open(path, 1);
        fine = f != NO_DISK && disk_write(f, b, (size_t)s.size, 0) && disk_sync(f);
        if (f != NO_DISK) disk_close(f);
        free(path);
        fine = fine && store_clean(&s, m);
    } else if (!n) {
        fine = disk_write(s.f, STORE_START, (size_t)STORE_START_LEN, 0) && disk_cut(s.f, STORE_START_LEN) && disk_sync(s.f);
        s.size = s.sure = STORE_START_LEN;
    } else if (n < s.size) {
        fine = disk_cut(s.f, n);
        s.size = n;
    } else if (b[n - 1] != '\n') { // an editor took it away
        fine = disk_write(s.f, "\n", 1, n);
        s.size++;
    }
    int bad_code = disk_fails();
    free(b);
    if (!fine) {
        const char *why = disk_why(bad_code);
        if (s.f != NO_DISK) disk_close(s.f);
        free(s.path);
        fail(line, "can't write the file \"%s\" (%s)", s.name, why);
    }
    if (!damaged && n) s.sure = s.told = sure;
    PathChar *left = disk_beside(s.path, ".new"); // from a cleaning that was interrupted
    if (disk_there(left)) disk_delete(left);
    free(left);

    static int started;
    if (!started++) {
        atexit(store_finish_all);
#ifdef _WIN32
        HANDLE h = CreateThread(NULL, 0, store_thread, NULL, 0, NULL);
        if (h) CloseHandle(h);
#else
        pthread_t h;
        if (!pthread_create(&h, NULL, store_thread, NULL)) pthread_detach(h);
#endif
    }
    store_lock();
    int i = 0;
    while (i < store_count && stores[i].f != NO_DISK) i++;
    if (i == store_count) {
        stores = realloc(stores, (size_t)(store_count + 1) * sizeof *stores);
        if (!stores) out_of_memory();
        store_count++;
        s.serial = 1;
    } else s.serial = stores[i].serial + 1;
    stores[i] = s;
    store_unlock();
    return s.serial << 20 | i;
}

// ---- from the JSON of the file to a value of the kind that the program wants
typedef struct {
    const char *p, *end;
    Text *json, *name;
    const char *file;
    int line, depth;
} Reader;
COLD _Noreturn static void reader_wrong(Reader *r, const char *want) {
    char x = r->p < r->end ? *r->p : 0;
    const char *is = x == '"' ? "a text" : x == '[' ? "a list" : x == '{' ? "a thing or a map" : x == 't' || x == 'f' ? "true or false" : x == '-' || (x >= '0' && x <= '9') ? "a number" : "nothing";
    fail(r->line, "what \"%.*s\" holds in \"%s\" is of another kind: there is %s where the program wants %s%s", (int)(r->name->len > 60 ? 60 : r->name->len), r->name->data, r->file, is, want,
         r->depth > 1 ? " (a start like [] says nothing about what is inside: use list(name, \"\") for texts, list(name, 0) for numbers...)" : "");
}
static void reader_space(Reader *r) {
    while (r->p < r->end && (*r->p == ' ' || *r->p == ',' || *r->p == ':')) r->p++;
}
static int reader_more(Reader *r, char close) { // is there another item?
    reader_space(r);
    if (r->p == r->end) return 0;
    if (*r->p != close) return 1;
    r->p++;
    return 0;
}
static Text *reader_text(Reader *r) {
    if (r->p == r->end || *r->p != '"') reader_wrong(r, "a text");
    const char *q = r->p + 1;
    while (q < r->end && *q != '"' && *q != '\\') q++;
    if (q < r->end && *q == '"') {
        Text *t = t_new(r->p + 1, (size_t)(q - r->p - 1));
        r->p = q + 1;
        return t;
    }
    Cut c = {r->json, r->p, r->end, lP_new(1), {0}, r->line, 0};
    json_string(&c, 's');
    free(c.s.p);
    r->p = c.p;
    Text *t = c.out->data[0];
    return t_new(t->data + 1, (size_t)t->len - 1);
}
static void reader_skip(Reader *r) { // a value that nobody wants anymore
    int deep = 0;
    do {
        reader_space(r);
        if (r->p == r->end) return;
        char x = *r->p;
        if (x == '"') reader_text(r);
        else {
            if (x == '{' || x == '[') deep++;
            if (x == '}' || x == ']') deep--;
            r->p++;
            if (x != '{' && x != '[' && x != '}' && x != ']')
                while (r->p < r->end && !strchr(",:]} ", *r->p)) r->p++;
        }
    } while (deep > 0);
}
static size_t reader_digits(Reader *r, char *b, size_t cap) {
    size_t n = 0;
    while (r->p + n < r->end && n + 1 < cap && r->p[n] && strchr("+-.eE0123456789", r->p[n])) b[n] = r->p[n], n++;
    b[n] = 0;
    return n;
}
static void reader_value(Reader *r, void *slot, const Type *t) {
    char b[64], *end;
    Val v = {0};
    reader_space(r);
    char x = r->p < r->end ? *r->p : 0;
    if (++r->depth > 500) reader_wrong(r, "something simpler");
    switch (t->kind) {
    case K_BOOL:
        if (x != 't' && x != 'f') reader_wrong(r, "true or false");
        *(uint8_t *)slot = x == 't';
        reader_skip(r);
        r->depth--;
        return;
    case K_INT: {
        size_t n = reader_digits(r, b, sizeof b);
        if (!n) reader_wrong(r, "a whole number");
        errno = 0;
        v.i = strtoll(b, &end, 10);
        if (*end || errno)
            fail(r->line, "what \"%.*s\" holds in \"%s\" is not a whole number but %s: give a decimal number as the start, like 0.0", (int)(r->name->len > 60 ? 60 : r->name->len), r->name->data, r->file, b);
        r->p += n;
        break;
    }
    case K_DEC: {
        size_t n = reader_digits(r, b, sizeof b);
        if (!n) reader_wrong(r, "a number");
        v.f = strtod(b, &end);
        r->p += n;
        break;
    }
    case K_TEXT: v.p = reader_text(r); break;
    case K_LIST: {
        if (x != '[') reader_wrong(r, "a list");
        r->p++;
        int k = t->a->kind;
        void *l = k == K_INT ? (void *)lI_new(0) : k == K_DEC ? (void *)lF_new(0) : k == K_BOOL ? (void *)lB_new(0) : (void *)lP_new(0);
        while (reader_more(r, ']')) {
            Val one = {0};
            reader_value(r, &one, t->a);
            if (k == K_INT) lI_add(l, one.i);
            else if (k == K_DEC) lF_add(l, one.f);
            else if (k == K_BOOL) lB_add(l, *(uint8_t *)&one);
            else lP_add(l, one.p);
        }
        v.p = l;
        break;
    }
    case K_MAP: {
        if (x != '{') reader_wrong(r, "a map");
        r->p++;
        int text = t->a->kind == K_TEXT;
        Map *m = map_new(!text && t->b->kind < K_TEXT);
        while (reader_more(r, '}')) {
            Val key = {0}, one = {0};
            const char *at = r->p;
            Text *name = reader_text(r);
            if (text) key.p = name;
            else {
                double d;
                if (!t_parse(name, &d)) r->p = at, reader_wrong(r, "a whole number");
                memcpy(b, name->data, name->len < 63 ? (size_t)name->len : 63);
                b[name->len < 63 ? name->len : 63] = 0;
                key.i = strtoll(b, NULL, 10);
            }
            reader_value(r, &one, t->b);
            *map_put(m, key, text) = one;
        }
        v.p = m;
        break;
    }
    default: {
        if (x != '{') reader_wrong(r, "a thing");
        r->p++;
        char *o = t->fresh(); // so what was added to the thing since then has its start
        for (int next = 0; reader_more(r, '}');) {
            Text *name = reader_text(r);
            int i = 0; // they are most often in the same order
            while (i < t->fields && (strlen(t->names[(next + i) % t->fields]) != (size_t)name->len || memcmp(t->names[(next + i) % t->fields], name->data, (size_t)name->len))) i++;
            if (i == t->fields) {
                reader_skip(r);
                continue;
            }
            next = (next + i) % t->fields;
            reader_value(r, o + t->offsets[next], t->types[next]);
            next++;
        }
        v.p = o;
    }
    }
    r->depth--;
    memcpy(slot, &v, slot_size(t));
}
// Puts what is under a name in the list `box`, instead of the value it has: that one says the kind.
static void store_read(int64_t i, Val values, const Type *t, Text *name, Val box, const Type *kind, int line) {
    (void)t;
    Store *s = store_get(i, line);
    Entry *e = map_look(values.p, (Val){.p = name}, 1);
    if (!e) return;
    Text *json = e->val.p;
    Reader r = {json->data, json->data + json->len, json, name, s->name, line, 0};
    reader_value(&r, ((ListP *)box.p)->data, kind->a);
    KEEP(json);
}

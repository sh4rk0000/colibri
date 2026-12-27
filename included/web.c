
// ---------------------------------------------------------------- web (comes after net.c)
// The program `curl` does the work: Windows and Mac have it, and it knows how to stay safe.
#ifndef __wasm__
#ifdef _WIN32
#include <sys/stat.h>
#else
#include <fcntl.h>
#include <signal.h>
#include <spawn.h>
#include <sys/wait.h>
extern char **environ;
#endif

// Starts curl, gives it `in`, fills `out` and `err`. The result is its exit code, -1 if it is missing.
#ifdef _WIN32
typedef struct {
    HANDLE h;
    Show *s;
} WebRead;
static DWORD WINAPI web_reader(void *p) {
    WebRead *r = p;
    char b[8192];
    DWORD got;
    while (ReadFile(r->h, b, sizeof b, &got, NULL) && got) sh(r->s, b, got);
    return 0;
}
static int web_curl(Show *in, Show *out, Show *err) {
    wchar_t path[MAX_PATH + 20], line[] = L"curl -q -K -";
    UINT n = GetSystemDirectoryW(path, MAX_PATH);
    if (!n || n >= MAX_PATH) return -1;
    wcscat(path, L"\\curl.exe");
    SECURITY_ATTRIBUTES share = {sizeof share, NULL, TRUE};
    HANDLE r[3], w[3];
    out_lock(); // one start at a time: no curl must keep the pipes of another one open
    for (int i = 0; i < 3; i++) {
        if (!CreatePipe(&r[i], &w[i], &share, 0)) {
            out_unlock();
            return -1;
        }
        SetHandleInformation(i ? r[i] : w[i], HANDLE_FLAG_INHERIT, 0); // our side stays here
    }
    STARTUPINFOW s = {.cb = sizeof s, .dwFlags = STARTF_USESTDHANDLES, .hStdInput = r[0], .hStdOutput = w[1], .hStdError = w[2]};
    PROCESS_INFORMATION p;
    BOOL ok = CreateProcessW(path, line, NULL, NULL, TRUE, CREATE_NO_WINDOW, NULL, NULL, &s, &p);
    CloseHandle(r[0]);
    CloseHandle(w[1]);
    CloseHandle(w[2]);
    out_unlock();
    DWORD code = (DWORD)-1;
    if (ok) {
        WebRead a = {r[1], out}, b = {r[2], err};
        HANDLE t = CreateThread(NULL, 0, web_reader, &b, 0, NULL), o = CreateThread(NULL, 0, web_reader, &a, 0, NULL);
        for (size_t at = 0; at < in->len;) {
            DWORD did;
            size_t k = in->len - at;
            if (!WriteFile(w[0], in->p + at, k > 65536 ? 65536 : (DWORD)k, &did, NULL)) break;
            at += did;
        }
        CloseHandle(w[0]);
        if (o) WaitForSingleObject(o, INFINITE), CloseHandle(o);
        if (t) WaitForSingleObject(t, INFINITE), CloseHandle(t);
        WaitForSingleObject(p.hProcess, INFINITE);
        GetExitCodeProcess(p.hProcess, &code);
        CloseHandle(p.hProcess);
        CloseHandle(p.hThread);
    } else CloseHandle(w[0]);
    CloseHandle(r[1]);
    CloseHandle(r[2]);
    return (int)code;
}
#else
static int web_curl(Show *in, Show *out, Show *err) {
    int p[3][2];
    out_lock(); // one start at a time: no curl must keep the pipes of another one open
    signal(SIGPIPE, SIG_IGN);
    for (int i = 0; i < 3; i++) {
        if (pipe(p[i])) {
            out_unlock();
            return -1;
        }
        fcntl(p[i][0], F_SETFD, FD_CLOEXEC);
        fcntl(p[i][1], F_SETFD, FD_CLOEXEC);
    }
    posix_spawn_file_actions_t a;
    posix_spawn_file_actions_init(&a);
    posix_spawn_file_actions_adddup2(&a, p[0][0], 0);
    posix_spawn_file_actions_adddup2(&a, p[1][1], 1);
    posix_spawn_file_actions_adddup2(&a, p[2][1], 2);
    char *args[] = {"curl", "-q", "-K", "-", NULL};
    pid_t pid;
    int bad = posix_spawnp(&pid, "curl", &a, NULL, args, environ);
    posix_spawn_file_actions_destroy(&a);
    close(p[0][0]);
    close(p[1][1]);
    close(p[2][1]);
    out_unlock();
    int code = -1;
    if (!bad) {
        for (size_t at = 0; at < in->len;) {
            ssize_t n = write(p[0][1], in->p + at, in->len - at);
            if (n < 0 && errno == EINTR) continue;
            if (n <= 0) break;
            at += (size_t)n;
        }
        close(p[0][1]);
        for (int i = 1; i < 3; i++) { // curl has little to say on the second one: it never waits for us
            char b[65536];
            ssize_t n;
            while ((n = read(p[i][0], b, sizeof b)) > 0 || (n < 0 && errno == EINTR))
                if (n > 0) sh(i == 1 ? out : err, b, (size_t)n);
        }
        while (waitpid(pid, &code, 0) < 0 && errno == EINTR) {}
        code = WIFEXITED(code) ? WEXITSTATUS(code) : 99;
        if (code == 127) code = -1;
    } else close(p[0][1]);
    close(p[1][0]);
    close(p[2][0]);
    return code;
}
#endif
#endif

static void web_quote(Show *s, const char *name, const char *p, int64_t n) { // one line of settings for curl
    sh(s, name, strlen(name));
    SH(s, " = \"");
    for (int64_t i = 0; i < n; i++) {
        const char *from = "\"\\\n\r\t\v", *to = "\"\\nrtv", *k = strchr(from, p[i]);
        if (p[i] && k) {
            char b[2] = {'\\', to[k - from]};
            sh(s, b, 2);
        } else sh(s, p + i, 1);
    }
    SH(s, "\"\n");
}
static Text *web_encode(Text *t, int line) {
    (void)line;
    Show s = {0};
    for (int64_t i = 0; i < t->len; i++) {
        unsigned char c = (unsigned char)t->data[i];
        char b[4];
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || (c && strchr("-_.~", c))) sh(&s, t->data + i, 1);
        else sh(&s, b, (size_t)snprintf(b, sizeof b, "%%%02X", c));
    }
    Text *r = t_new(s.p, s.len);
    free(s.p);
    return r;
}
static void web_address(Show *s, Text *t) { // spaces and accents
    for (int64_t i = 0; i < t->len; i++) {
        unsigned char c = (unsigned char)t->data[i];
        char b[4];
        if (c > 32 && c < 127 && c != '"') sh(s, t->data + i, 1);
        else sh(s, b, (size_t)snprintf(b, sizeof b, "%%%02X", c));
    }
}
static int web_shown(Text *address) { return (int)(address->len > 200 ? 200 : address->len); }
static void web_check(Text *address, Text *method, Text *data, int line) {
    if (!(address->len > 7 && !memcmp(address->data, "http://", 7)) && !(address->len > 8 && !memcmp(address->data, "https://", 8)))
        fail(line, "\"%.*s\" is not the address of a page (it must start with https://)", web_shown(address), address->data);
    for (int64_t i = 0; i < method->len; i++) { // a space or a new line would begin something else
        char c = method->data[i];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '-')) fail(line, "\"%.*s\" is not a method (try GET, POST, PUT, PATCH or DELETE)", (int)(method->len > 40 ? 40 : method->len), method->data);
    }
    if (memchr(data->data, 0, (size_t)data->len)) fail(line, "this data has a letter number 0, it can't be sent");
}
static void web_answered(Text *address, int answer, int line) {
    if (answer >= 400) fail(line, "\"%.*s\" answered %d%s", web_shown(address), address->data, answer, answer == 404 ? " (this page doesn't exist)" : "");
}
#ifdef __wasm__
PAGE(fetch) void page_fetch(const char *address, size_t address_n, const char *method, size_t method_n, const char *headers, size_t headers_n, const char *data, size_t data_n, int now); // now: the browser waits too
static int web_status; // the number of the answer, 0: there is none
FOR_PAGE(got) void page_got(int status) { web_status = status; }
static Text *web_run(Text *address, Text *method, Text *headers, Text *data, Text *file, int line) {
    web_check(address, method, data, line);
    if (!waking) {
        Show url = {0};
        web_address(&url, address);
        out_flush();
        page_fetch(url.p, url.len, method->data, (size_t)method->len, headers->data, (size_t)headers->len, data->data, (size_t)data->len, no_pause);
        free(url.p);
        if (!no_pause) {
            pausing = 1;
            return NULL;
        }
    }
    waking = 0;
    if (!web_status) fail(line, "can't reach \"%.*s\": wrong address, no Internet, or this site doesn't let the pages of others read it", web_shown(address), address->data);
    web_answered(address, web_status, line);
    if (!file->len) return t_new(given, given_n);
    write_file(file, t_new(given, given_n), "wb", line);
    return &t_empty;
}
#else
static Text *web_run(Text *address, Text *method, Text *headers, Text *data, Text *file, int line) {
    int shown = web_shown(address);
    web_check(address, method, data, line);
    Show in = {0}, out = {0}, err = {0}, url = {0};
    web_address(&url, address);
    SH(&in, "silent\nshow-error\nlocation\ngloboff\nmax-redirs = 10\nconnect-timeout = 20\nspeed-limit = 1\nspeed-time = 60\n"
            "proto = \"=http,https\"\nproto-redir = \"=http,https\"\nuser-agent = \"Colibri\"\nwrite-out = \"\\n%{http_code}\"\n");
    web_quote(&in, "url", url.p, (int64_t)url.len);
    if (file->len) {
        SH(&in, "fail\n");
        int out_of_here = file->len == 1 && file->data[0] == '-'; // for curl, that is not a file but the screen
        web_quote(&in, "output", out_of_here ? "./-" : file->data, out_of_here ? 3 : file->len);
    } else if (method->len) {
        web_quote(&in, "request", method->data, method->len);
        if (data->len || !memcmp(method->data, "P", 1)) web_quote(&in, "data-raw", data->data, data->len);
    }
    for (const char *p = headers->data, *end = p + headers->len; p < end;) {
        const char *q = memchr(p, '\n', (size_t)(end - p));
        if (!q) q = end;
        const char *v = memchr(p, ':', (size_t)(q - p));
        // for curl, @ is the name of a file, and nothing after the : takes a header away
        if (!v || v == p || *p == '@') fail(line, "\"%.*s\" can't be the name of a header (use letters, digits and -)", (int)(v ? v - p > 60 ? 60 : v - p : 0), p);
        const char *w = v + 1;
        while (w < q && *w == ' ') w++;
        Show h = {0};
        sh(&h, p, (size_t)((w == q ? v : q) - p));
        if (w == q) SH(&h, ";");
        web_quote(&in, "header", h.p, (int64_t)h.len);
        free(h.p);
        p = q + 1;
    }
    int code = web_curl(&in, &out, &err);
    free(in.p);
    free(url.p);
    size_t n = out.len; // the last line is the number of the answer
    while (n && out.p[n - 1] != '\n') n--;
    int answer = 0;
    if (n) {
        char b[8] = {0};
        memcpy(b, out.p + n, out.len - n < 7 ? out.len - n : 7);
        answer = atoi(b);
        n--;
    }
    if (code || answer >= 400) {
        char why[300] = "";
        if (err.len) snprintf(why, sizeof why, "%.*s", (int)(err.len > 280 ? 280 : err.len), err.p);
        why[strcspn(why, "\r\n")] = 0;
        free(out.p);
        free(err.p);
        if (code == -1) fail(line, "this needs the program `curl`, please install it");
        web_answered(address, answer, line);
        if (code == 6 || code == 7) fail(line, "can't reach \"%.*s\": wrong address, or no Internet", shown, address->data);
        fail(line, "can't get \"%.*s\" (%s)", shown, address->data, why);
    }
    Text *r = t_new(out.p, n);
    free(out.p);
    free(err.p);
    return r;
}
#endif

// ---------------------------------------------------------------- reading what a browser sends
typedef struct {
    const char *p;
    size_t n;
} Piece;
static int piece_is(Piece a, const char *b) { // without looking at capital letters
    size_t n = strlen(b);
    if (a.n != n) return 0;
    for (size_t i = 0; i < n; i++)
        if ((a.p[i] >= 'A' && a.p[i] <= 'Z' ? a.p[i] | 32 : a.p[i]) != b[i]) return 0;
    return 1;
}
static Piece piece_trim(Piece a) {
    while (a.n && (*a.p == ' ' || *a.p == '\t')) a.p++, a.n--;
    while (a.n && (a.p[a.n - 1] == ' ' || a.p[a.n - 1] == '\t')) a.n--;
    return a;
}
// What comes before the next `stop`; the rest stays in *all.
static Piece piece_cut(Piece *all, char stop) {
    const char *q = all->n ? memchr(all->p, stop, all->n) : NULL;
    Piece r = {all->p, q ? (size_t)(q - all->p) : all->n};
    all->p += r.n + (q != NULL);
    all->n -= r.n + (q != NULL);
    return r;
}
static int is_token(Piece a) { // the names that HTTP allows
    for (size_t i = 0; i < a.n; i++) {
        unsigned char c = (unsigned char)a.p[i];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || (c && strchr("!#$%&'*+-.^_`|~", c)))) return 0;
    }
    return a.n > 0;
}
static int hex_digit(char x) { return x >= '0' && x <= '9' ? x - '0' : x >= 'a' && x <= 'f' ? x - 'a' + 10 : x >= 'A' && x <= 'F' ? x - 'A' + 10 : -1; }
// %41 becomes A. Gives 0 if a % is followed by something else (it then stays as it is).
static int web_decode(Show *s, Piece a, int plus) {
    int fine = 1;
    for (size_t i = 0; i < a.n; i++) {
        char c = a.p[i];
        if (c == '+' && plus) c = ' ';
        else if (c == '%') {
            int h = i + 2 < a.n ? hex_digit(a.p[i + 1]) : -1, l = i + 2 < a.n ? hex_digit(a.p[i + 2]) : -1;
            if (h >= 0 && l >= 0) c = (char)(h * 16 + l), i += 2;
            else fine = 0;
        }
        sh(s, &c, 1);
    }
    return fine;
}
// Strangers can send anything: what is not correct UTF-8, and the letter number 0, become a �.
static Text *web_clean(const char *p, size_t n) {
    Show s = {0};
    size_t from = 0;
    for (size_t i = 0; i < n;) {
        unsigned char c = (unsigned char)p[i];
        size_t k = c == 0 ? 0 : c < 0x80 ? 1 : c >= 0xC2 && c < 0xE0 ? 2 : c >= 0xE0 && c < 0xF0 ? 3 : c >= 0xF0 && c < 0xF5 ? 4 : 0;
        if (k > n - i) k = 0;
        for (size_t j = 1; j < k; j++)
            if ((p[i + j] & 0xC0) != 0x80) k = 0;
        if (k > 2) {
            unsigned char d = (unsigned char)p[i + 1];
            if ((c == 0xE0 && d < 0xA0) || (c == 0xED && d >= 0xA0) || (c == 0xF0 && d < 0x90) || (c == 0xF4 && d >= 0x90)) k = 0;
        }
        if (k) {
            i += k;
            continue;
        }
        sh(&s, p + from, i - from);
        SH(&s, "\xEF\xBF\xBD");
        from = ++i;
    }
    if (!from) return t_new(p, n);
    sh(&s, p + from, n - from);
    Text *t = t_new(s.p, s.len);
    free(s.p);
    return t;
}
static Text *web_decoded(Piece a, int plus) {
    Show s = {0};
    web_decode(&s, a, plus);
    Text *t = web_clean(s.p, s.len);
    free(s.p);
    return t;
}
// The next line `name: value`. 0 at the end, -1 when it is broken.
static int web_line(Piece *all, Piece *name, Piece *value) {
    Piece l = piece_cut(all, '\n');
    if (l.n && l.p[l.n - 1] == '\r') l.n--;
    if (!l.n) return 0;
    *name = piece_cut(&l, ':');
    if (l.p == name->p + name->n || !is_token(*name)) return -1; // no `:`
    *value = piece_trim(l);
    for (size_t i = 0; i < value->n; i++)
        if (((unsigned char)value->p[i] < 32 && value->p[i] != '\t') || value->p[i] == 127) return -1;
    return 1;
}
// All the values under a name: in name=a&name=b, in the first lines of a page, in its cookies.
static ListP *web_fields(Text *t, Text *name, int line) {
    (void)line;
    ListP *l = lP_new(0);
    for (Piece all = {t->data, (size_t)t->len}; all.n;) {
        Piece v = piece_cut(&all, '&'), k = piece_cut(&v, '=');
        if (t_eq(web_decoded(k, 1), name)) lP_add(l, web_decoded(v, 1));
    }
    KEEP(t);
    return l;
}
static ListP *web_headers(Text *t, Text *name, int line) {
    (void)line;
    ListP *l = lP_new(0);
    Piece all = {t->data, (size_t)t->len}, k, v;
    Text *low = t_case(name, 0);
    char b[128];
    if (low->len >= (int64_t)sizeof b) return l;
    memcpy(b, low->data, (size_t)low->len);
    b[low->len] = 0;
    while (web_line(&all, &k, &v) > 0)
        if (piece_is(k, b)) lP_add(l, web_clean(v.p, v.n));
    KEEP(t);
    return l;
}
static ListP *web_cookies(Text *t, Text *name, int line) {
    (void)line;
    ListP *l = lP_new(0);
    Piece all = {t->data, (size_t)t->len}, k, v;
    while (web_line(&all, &k, &v) > 0) {
        if (!piece_is(k, "cookie")) continue;
        while (v.n) {
            Piece one = piece_cut(&v, ';'), n = piece_cut(&one, '=');
            if (t_eq(web_decoded(piece_trim(n), 0), name)) lP_add(l, web_decoded(piece_trim(one), 0));
        }
    }
    KEEP(t);
    return l;
}
// A line for the start of an answer. Nothing in the value can begin another line.
static Text *web_header(Text *name, Text *value, int line) {
    static const char *const ours[] = {"content-length", "content-type", "transfer-encoding", "connection", "date"};
    Piece k = {name->data, (size_t)name->len};
    int shown = (int)(name->len > 60 ? 60 : name->len);
    if (!is_token(k)) fail(line, "\"%.*s\" can't be the name of a header (use letters, digits and -)", shown, name->data);
    for (int i = 0; i < 5; i++)
        if (piece_is(k, ours[i])) fail(line, "the header \"%.*s\" is written by `answer` itself%s", shown, name->data, i == 1 ? ": give it a type" : "");
    Show s = {0};
    sh(&s, name->data, (size_t)name->len);
    SH(&s, ": ");
    size_t from = s.len;
    sh(&s, value->data, (size_t)value->len);
    for (size_t i = from; i < s.len; i++)
        if ((unsigned char)s.p[i] < 32 || s.p[i] == 127) s.p[i] = ' ';
    SH(&s, "\r\n");
    Text *t = t_new(s.p, s.len);
    free(s.p);
    return t;
}
static Text *web_place(Text *address, int line) { // for a redirection
    (void)line;
    Show s = {0};
    web_address(&s, address);
    Text *t = t_new(s.p, s.len);
    free(s.p);
    return t;
}

#ifndef __wasm__
// ---------------------------------------------------------------- what comes in pieces
// A form with files, or a request that doesn't say its size, is understood while it arrives: the
// texts stay in the memory, the files go to one temporary file. So a big file never fills the memory.
#define BODY_MAX ((size_t)10 << 20)  // of texts
#define HELD_MAX ((size_t)200 << 20) // what all the visitors together have sent
#define PARTS_MAX 1000
typedef struct {
    int64_t id, from, size; // where it is in the temporary file
    char *words;            // three texts: the name in the form, its own name, its type
} Upload;
enum { FORM_START, FORM_BORDER, FORM_HEAD, FORM_INSIDE, FORM_END };
typedef struct {
    int64_t left, got, max; // left: in this piece. got: everything until now
    double begun;
    uint8_t chunked, line, form, step, in_file, done; // line: 0 the size of a piece, 1 its end, 2 the last lines
    char border[76];
    size_t border_n, heads;
    int parts, count, file;
    int64_t file_size;
    Upload *uploads;
    Show text, rest; // text: the body, or the fields written like in an address. rest: a start of something
} Body;
static size_t held;
static int64_t on_disk;

static void body_free(Body *b) {
    if (!b) return;
    if (b->file >= 0) close(b->file);
    on_disk -= b->file_size;
    held -= b->text.cap + b->rest.cap;
    for (int i = 0; i < b->count; i++) free(b->uploads[i].words);
    free(b->uploads);
    free(b->text.p);
    free(b->rest.p);
    free(b);
}
static Body *body_new(int64_t size, int chunked, int64_t max, Piece border) {
    Body *b = calloc(1, sizeof *b);
    if (!b) out_of_memory();
    *b = (Body){.left = size, .chunked = (uint8_t)chunked, .max = max, .form = border.n > 0, .file = -1, .begun = now_seconds()};
    if (b->form) {
        memcpy(b->border, "\r\n--", 4);
        memcpy(b->border + 4, border.p, border.n);
        b->border_n = border.n + 4;
        SH(&b->rest, "\r\n"); // the first border can be at the very start
        held += b->rest.cap;
    }
    return b;
}
// These give NULL, or what is wrong, and then *status.
static const char *body_keep(Show *s, const char *p, size_t n, int *status) {
    size_t before = s->cap;
    if (s->len + n > s->cap && held + n > HELD_MAX) {
        *status = 503;
        return "This site is busy, please try again later.";
    }
    sh(s, p, n);
    held += s->cap - before;
    return NULL;
}
static int temp_file(void) { // without a name: it goes away with us, even after a crash. -1: no room
#ifdef _WIN32
    wchar_t dir[MAX_PATH + 1], name[MAX_PATH + 1];
    DWORD n = GetTempPathW(MAX_PATH + 1, dir);
    if (!n || n > MAX_PATH || !GetTempFileNameW(dir, L"col", 0, name)) return -1;
    HANDLE h = CreateFileW(name, GENERIC_READ | GENERIC_WRITE | DELETE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL | FILE_FLAG_DELETE_ON_CLOSE, NULL);
    if (h == INVALID_HANDLE_VALUE) {
        DeleteFileW(name);
        return -1;
    }
    int f = _open_osfhandle((intptr_t)h, _O_RDWR | _O_BINARY);
    if (f < 0) CloseHandle(h);
    return f;
#else
    const char *dirs[] = {getenv("TMPDIR"), "/var/tmp", "/tmp", "."}; // on many Linux, /tmp is in the memory
    for (int i = 0; i < 4; i++) {
        char name[1024];
        if (!dirs[i] || !*dirs[i] || snprintf(name, sizeof name, "%s/colibri-XXXXXX", dirs[i]) >= (int)sizeof name) continue;
        int f = mkstemp(name);
        if (f < 0) continue;
        unlink(name);
        fcntl(f, F_SETFD, FD_CLOEXEC);
        return f;
    }
    return -1;
#endif
}
static int file_put(int file, const char *p, size_t n) { // 0: the disk is full
    while (n) {
        int64_t k = write(file, p, n > 65536 ? 65536 : (unsigned)n);
        if (k < 0 && errno == EINTR) continue;
        if (k <= 0) return 0;
        p += k;
        n -= (size_t)k;
    }
    return 1;
}
static const char *form_inside(Body *b, const char *p, size_t n, int *status) {
    if (b->in_file) {
        int64_t all = b->max * 20 > (int64_t)HELD_MAX ? b->max * 20 : (int64_t)HELD_MAX;
        if (on_disk + (int64_t)n > all) {
            *status = 503;
            return "This site is busy, please try again later.";
        }
        if (b->file < 0) b->file = temp_file();
        if (b->file < 0 || !file_put(b->file, p, n)) {
            *status = 507;
            return "This site has no room left for files.";
        }
        b->uploads[b->count - 1].size += (int64_t)n;
        b->file_size += (int64_t)n;
        on_disk += (int64_t)n;
        return NULL;
    }
    Show s = {0};
    for (size_t i = 0; i < n; i++) {
        unsigned char c = (unsigned char)p[i];
        char h[4];
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9')) sh(&s, p + i, 1);
        else sh(&s, h, (size_t)snprintf(h, sizeof h, "%%%02X", c));
    }
    const char *why = NULL;
    if (b->text.len + s.len > BODY_MAX) {
        *status = 413;
        why = "The texts of this form are too big for this site.";
    } else why = body_keep(&b->text, s.p, s.len, status);
    free(s.p);
    return why;
}
// The next `name="value"` after a ; and 0 at the end. Browsers write " as %22, and curl as \".
static int form_word(Piece *all, Piece *name, Show *value) {
    value->len = 0;
    for (;;) {
        while (all->n && strchr("; \t", *all->p)) all->p++, all->n--;
        if (!all->n) return 0;
        size_t i = 0;
        while (i < all->n && all->p[i] != '=' && all->p[i] != ';') i++;
        *name = piece_trim((Piece){all->p, i});
        int has = i < all->n && all->p[i] == '=';
        all->p += i + (size_t)has;
        all->n -= i + (size_t)has;
        if (!has) continue;
        if (all->n && *all->p == '"') {
            const char *p = all->p + 1, *end = all->p + all->n;
            while (p < end && *p != '"') {
                if (*p == '\\' && p + 1 < end && p[1] == '"') p++;
                else if (end - p > 2 && !memcmp(p, "%22", 3)) {
                    SH(value, "\"");
                    p += 3;
                    continue;
                }
                sh(value, p++, 1);
            }
            if (p < end) p++;
            all->n = (size_t)(end - p);
            all->p = p;
        } else {
            Piece v = piece_trim(piece_cut(all, ';'));
            sh(value, v.p, v.n);
        }
        return 1;
    }
}
static const char *form_part(Body *b, Piece lines, int *status) { // the start of one part: its name, and is it a file?
    static int64_t ids;
    const char *broken = "This form is broken.";
    if (++b->parts > PARTS_MAX || (b->heads += lines.n) > 256 << 10) {
        *status = 413;
        return "This form has too many parts.";
    }
    Piece name, value, type = {"text/plain", 10};
    Show field = {0}, file = {0}, word = {0};
    int fields = 0, files = 0, r;
    while ((r = web_line(&lines, &name, &value)) > 0) {
        if (piece_is(name, "content-type")) type = value;
        if (!piece_is(name, "content-disposition")) continue;
        if (!piece_is(piece_trim(piece_cut(&value, ';')), "form-data")) break;
        while (form_word(&value, &name, &word)) {
            if (piece_is(name, "name") && !fields++) sh(&field, word.p, word.len);
            if (piece_is(name, "filename") && !files++) sh(&file, word.p, word.len);
        }
    }
    free(word.p);
    const char *why = NULL;
    b->in_file = files > 0;
    if (r || !fields) why = broken;
    else if (files) {
        if (!(b->count & (b->count - 1))) {
            b->uploads = realloc(b->uploads, (size_t)(b->count ? b->count * 2 : 1) * sizeof *b->uploads);
            if (!b->uploads) out_of_memory();
        }
        sh(&field, "", 1);
        sh(&field, file.p, file.len);
        sh(&field, "", 1);
        sh(&field, type.p, type.n);
        sh(&field, "", 1);
        b->uploads[b->count++] = (Upload){++ids, b->file_size, 0, field.p};
        field.p = NULL;
    } else {
        why = body_keep(&b->text, "&", b->text.len > 0, status);
        if (!why) why = form_inside(b, field.p, field.len, status);
        if (!why) why = body_keep(&b->text, "=", 1, status);
    }
    free(field.p);
    free(file.p);
    return why;
}
static const char *form_add(Body *b, const char *p, size_t n, int *status) {
    const char *broken = "This form is broken.", *why = body_keep(&b->rest, p, n, status);
    size_t at = 0;
    while (!why) {
        const char *x = b->rest.p + at, *q;
        size_t k = b->rest.len - at;
        if (b->step == FORM_END) at += k; // nothing after the last border counts
        if (b->step == FORM_END || k < 2) break;
        if (b->step == FORM_BORDER) {
            if (!memcmp(x, "--", 2)) b->step = FORM_END;
            else if (!memcmp(x, "\r\n", 2)) b->step = FORM_HEAD;
            else why = broken;
            at += 2;
        } else if (b->step == FORM_HEAD) {
            q = mem_find(x, k, "\r\n\r\n", 4);
            if (k > 8192 && (!q || q - x > 8192)) why = broken;
            if (!q || why) break;
            why = form_part(b, (Piece){x, (size_t)(q - x) + 2}, status);
            b->step = FORM_INSIDE;
            at += (size_t)(q - x) + 4;
        } else {
            q = mem_find(x, k, b->border, b->border_n);
            size_t take = q ? (size_t)(q - x) : k < b->border_n ? 0 : k - b->border_n + 1; // the end can be the start of a border
            if (take && b->step == FORM_INSIDE) why = form_inside(b, x, take, status);
            at += take;
            if (!q) break;
            at += b->border_n;
            b->step = FORM_BORDER;
        }
    }
    if (at) memmove(b->rest.p, b->rest.p + at, b->rest.len -= at);
    return why;
}
// Takes the *n bytes that arrived. What comes after the end of the body stays there, and *n says how many.
static const char *body_add(Body *b, char *in, size_t *n, int *status) {
    const char *why = NULL, *broken = "This request is broken.";
    char *p = in, *end = in + *n;
    *status = 400;
    while (!b->done && !why) {
        if (b->left) {
            size_t k = (int64_t)(end - p) < b->left ? (size_t)(end - p) : (size_t)b->left;
            if (!k) break;
            b->left -= (int64_t)k;
            b->got += (int64_t)k;
            why = b->form ? form_add(b, p, k, status) : body_keep(&b->text, p, k, status);
            p += k;
            continue;
        }
        if (!b->chunked) {
            b->done = 1;
            break;
        }
        char *q = p < end ? memchr(p, '\n', (size_t)(end - p)) : NULL;
        if (!q) {
            if (end - p > 4096) why = broken;
            break;
        }
        Piece l = {p, (size_t)(q - p)};
        p = q + 1;
        if (!l.n || l.p[l.n - 1] != '\r') return broken;
        l.n--;
        if (b->line == 2) { // lines after the end: nobody needs them
            if (!l.n) b->done = 1;
            else if ((b->heads += l.n) > 512 << 10) why = broken;
        } else if (b->line == 1) {
            if (l.n) why = broken;
            b->line = 0;
        } else {
            Piece size = piece_cut(&l, ';');
            if (!size.n || size.n > 12) return broken;
            for (size_t i = 0; i < size.n; i++) {
                int d = hex_digit(size.p[i]);
                if (d < 0) return broken;
                b->left = b->left * 16 + d;
            }
            b->line = b->left ? 1 : 2;
            if (b->left > b->max - b->got) {
                *status = 413;
                return "This is too big for this site.";
            }
        }
    }
    if (b->done && b->form && b->step != FORM_END && !why) why = "The end of this form is missing.";
    *n = (size_t)(end - p);
    memmove(in, p, *n);
    return why;
}

// ---------------------------------------------------------------- a site
// `site_next` looks after all the visitors at once and never waits for one of them: the program
// only sees whole requests, one after the other. The limits keep strangers from filling the memory.
#define HEAD_MAX ((size_t)16384)
#define VISITORS_MAX 1000
enum { V_FREE, V_HELLO, V_READING, V_ASKED, V_SENDING, V_LEAVING };
typedef struct {
    int state;
    Sock s;
#ifdef HTTPS
    void *tls;          // NULL: it came without https
    uint8_t want_write, more; // more: something arrived that only `tls` knows
#endif
    uint8_t keep, gone, fresh; // gone: it won't send more. fresh: something came, not looked at yet
    uint8_t head_only, late; // late: refused before the end of its request
    char *in; // its request
    size_t len, cap, looked, head, body; // head and body: their sizes, once the head is complete
    Piece method, path, query, lines; // p counts from `in`: see visitor_piece
    Body *big; // when the body doesn't stay in `in`
    Show out;  // our answer: from `at` on
    size_t at;
    int file; // then this file
    int64_t left;
    double since, until;
    char host[64];
} Visitor;
typedef struct {
    int net, count, turn, asked;
#ifdef HTTPS
    int http; // the other door, that sends everybody to https, or -1
    void *keys;
    char *crt, *key;  // the names of the files
    Show now, next;   // what was in them, and what is there now and doesn't work
    uint8_t bad, told; // bad: what is in `next` was there the last time. told: and the program said it
    double checked;
#endif
    uint8_t everybody;
    int64_t max; // the size of a request
    Visitor *list;
    struct pollfd *polls;
} Site;
static Site *sites;
static int site_count;

// Both give how many bytes, 0 when the visitor sends nothing more, -1 for later, -2 when it is gone.
static int64_t sock_take(int64_t s, char *p, size_t n) {
    for (;;) {
        int64_t k = recv((Sock)s, p, n > 1 << 20 ? 1 << 20 : n, 0);
        if (k >= 0) return k;
        if (!SOCK_INTERRUPTED) return SOCK_WOULD_WAIT ? -1 : -2;
    }
}
static int64_t sock_put(int64_t s, char *p, size_t n) {
    for (;;) {
        int64_t k = send((Sock)s, p, n > 1 << 20 ? 1 << 20 : n, SOCK_FLAGS);
        if (k > 0) return k;
        if (k == 0 || !SOCK_INTERRUPTED) return k < 0 && SOCK_WOULD_WAIT ? -1 : -2;
    }
}
#ifdef HTTPS // these are in https.c
int https_keys(void **to, const char *crt, size_t crt_n, const char *key, size_t key_n);
void https_keys_free(void *keys);
int https_ends(void *keys, int days);
int https_ours(void *keys);
int https_make(char *crt, char *key, size_t room);
void *https_new(void *keys, int64_t who, int64_t (*put)(int64_t, char *, size_t), int64_t (*take)(int64_t, char *, size_t));
void https_free(void *t);
int https_hello(void *t);
int64_t https_take(void *t, char *p, size_t n);
int64_t https_put(void *t, const char *p, size_t n);
void https_bye(void *t);
static int64_t visitor_take(Visitor *v, char *p, size_t n) { return v->tls ? https_take(v->tls, p, n) : sock_take(v->s, p, n); }
static int64_t visitor_put(Visitor *v, char *p, size_t n) { return v->tls ? https_put(v->tls, p, n) : sock_put(v->s, p, n); }
#else
#define visitor_take(v, p, n) sock_take((v)->s, p, n)
#define visitor_put(v, p, n) sock_put((v)->s, p, n)
#endif

static void visitor_close(Visitor *v) {
#ifdef HTTPS
    https_free(v->tls);
#endif
    sock_close(v->s);
    if (v->file >= 0) close(v->file);
    held -= v->cap;
    body_free(v->big);
    free(v->in);
    free(v->out.p);
    memset(v, 0, sizeof *v);
}
static void visitor_is(Visitor *v, int state, double seconds) {
    v->state = state;
    v->since = now_seconds();
    v->until = v->since + seconds;
}
static void visitor_sent(Visitor *v) { // ready for its next request
    v->out.len = v->at = 0;
    if (v->out.cap > 65536) free(v->out.p), v->out = (Show){0};
    if (v->file >= 0) close(v->file);
    v->file = -1;
    if (v->gone) {
        visitor_close(v);
        return;
    }
    if (!v->keep) { // closing at once could destroy the end of our answer
#ifdef HTTPS
        if (v->tls) https_bye(v->tls);
#endif
        shutdown(v->s, 1);
        visitor_is(v, V_LEAVING, v->late ? 15 : 2);
        return;
    }
    size_t used = v->head + v->body;
    v->len -= used;
    if (v->len) memmove(v->in, v->in + used, v->len);
    else if (v->cap > 65536) {
        free(v->in);
        held -= v->cap;
        v->in = NULL;
        v->cap = 0;
    }
    v->head = v->body = v->looked = 0;
    v->fresh = v->len > 0;
    visitor_is(v, V_READING, v->len ? 10 : 30);
}
static void visitor_send(Visitor *v) { // as much as it takes without waiting
    if (v->big) { // its files are not needed any more
        body_free(v->big);
        v->big = NULL;
    }
    for (int turns = 0; turns < 16; turns++) { // a big file leaves time for the others
        if (v->left && (v->at == v->out.len || (!v->at && v->out.len < 4096))) { // the start of a file leaves with the first lines
            char b[65536];
            int64_t n = read(v->file, b, v->left < (int64_t)sizeof b ? (size_t)v->left : sizeof b);
            if (n <= 0) { // the file became smaller
                visitor_close(v);
                return;
            }
            v->left -= n;
            if (v->at) v->out.len = v->at = 0;
            sh(&v->out, b, (size_t)n);
        }
        while (v->at < v->out.len) {
            int64_t n = visitor_put(v, v->out.p + v->at, v->out.len - v->at);
            if (n > 0) {
                v->at += (size_t)n;
                v->until = 0; // it moves
                continue;
            }
            if (n == -1) goto later;
            visitor_close(v);
            return;
        }
        if (!v->left) {
            visitor_sent(v);
            return;
        }
    }
later:
    if (v->state != V_SENDING || !v->until) visitor_is(v, V_SENDING, 20);
}

static const char *status_name(int status) {
    static const struct {
        int n;
        const char *name;
    } all[] = {{200, "OK"}, {201, "Created"}, {202, "Accepted"}, {204, "No Content"}, {206, "Partial Content"}, {301, "Moved Permanently"}, {302, "Found"}, {303, "See Other"}, {304, "Not Modified"}, {307, "Temporary Redirect"}, {308, "Permanent Redirect"}, {400, "Bad Request"}, {401, "Unauthorized"}, {403, "Forbidden"}, {404, "Not Found"}, {405, "Method Not Allowed"}, {408, "Request Timeout"}, {409, "Conflict"}, {410, "Gone"}, {411, "Length Required"}, {413, "Content Too Large"}, {416, "Range Not Satisfiable"}, {418, "I'm a teapot"}, {422, "Unprocessable Content"}, {429, "Too Many Requests"}, {431, "Request Header Fields Too Large"}, {500, "Internal Server Error"}, {501, "Not Implemented"}, {503, "Service Unavailable"}, {505, "HTTP Version Not Supported"}, {507, "Insufficient Storage"}};
    for (size_t i = 0; i < sizeof all / sizeof *all; i++)
        if (all[i].n == status) return all[i].name;
    return "Other";
}
// The first lines of an answer. `size` is the one of what follows.
static void visitor_head(Visitor *v, int status, const char *type, size_t type_n, const char *more, size_t more_n, int64_t size) {
    static char date[40];
    static time_t date_of;
    time_t now = time(NULL);
    if (now != date_of) {
        struct tm *g = gmtime(&now);
        if (g) strftime(date, sizeof date, "%a, %d %b %Y %H:%M:%S GMT", g);
        date_of = now;
    }
    char b[256];
    sh(&v->out, b, (size_t)snprintf(b, sizeof b, "HTTP/1.1 %d %s\r\nDate: %s\r\nX-Content-Type-Options: nosniff\r\n", status, status_name(status), date));
    if (status != 204 && status != 304) {
        SH(&v->out, "Content-Type: ");
        sh(&v->out, type, type_n);
        sh(&v->out, b, (size_t)snprintf(b, sizeof b, "\r\nContent-Length: %lld\r\n", (long long)size));
    }
    if (v->keep) SH(&v->out, "Connection: keep-alive\r\n");
    else SH(&v->out, "Connection: close\r\n");
    sh(&v->out, more, more_n);
    SH(&v->out, "\r\n");
}
static void visitor_refuse(Visitor *v, int status, const char *why) { // a broken request: no way to know where the next one starts
    v->keep = 0;
    v->late = v->body || v->big;
    visitor_head(v, status, "text/plain; charset=utf-8", 25, "", 0, (int64_t)strlen(why) + 1);
    if (!v->head_only) {
        sh(&v->out, why, strlen(why));
        SH(&v->out, "\n");
    }
    visitor_send(v);
}
static Piece visitor_piece(Visitor *v, Piece a) { return (Piece){v->in + (size_t)a.p, a.n}; }
static Piece visitor_mark(Visitor *v, Piece a) { return (Piece){(const char *)(size_t)(a.p - v->in), a.n}; }

static int host_is_here(Piece h) { // localhost:8000, 127.0.0.1:8000 or [::1]:8000
    size_t n = h.n;
    while (n && h.p[n - 1] >= '0' && h.p[n - 1] <= '9') n--;
    if (n && h.p[n - 1] == ':') h.n = n - 1;
    return piece_is(h, "localhost") || piece_is(h, "127.0.0.1") || piece_is(h, "[::1]") || (h.n > 10 && piece_is((Piece){h.p + h.n - 10, 10}, ".localhost"));
}
// Understands the head of a request. Gives NULL, or what is wrong with it, and then *status.
static const char *visitor_head_in(Site *s, Visitor *v, int *status, int *expects) {
    Piece all = {v->in, v->head}, first = piece_cut(&all, '\n'), name, value;
    if (first.n && first.p[first.n - 1] == '\r') first.n--;
    Piece method = piece_cut(&first, ' '), target = piece_cut(&first, ' ');
    *status = 400;
    if (!is_token(method) || method.n > 20 || !target.n || first.n != 8 || memcmp(first.p, "HTTP/", 5)) return "This is not a correct request.";
    if (memcmp(first.p, "HTTP/1.1", 8) && memcmp(first.p, "HTTP/1.0", 8)) {
        *status = 505;
        return "This site only speaks HTTP/1.1.";
    }
    int old = first.p[7] == '0';
    v->keep = !old;
    v->head_only = method.n == 4 && !memcmp(method.p, "HEAD", 4);
    if (target.n > 7 && !memcmp(target.p, "http://", 7)) { // the long form, for proxies
        target.p += 7;
        target.n -= 7;
        while (target.n && *target.p != '/') target.p++, target.n--;
    }
    for (size_t i = 0; i < target.n; i++)
        if ((unsigned char)target.p[i] <= 32 || target.p[i] == 127 || target.p[i] == '#') return "This address is broken.";
    if (!target.n || *target.p != '/') return "This address is broken.";
    v->method = visitor_mark(v, method);
    v->lines = visitor_mark(v, all);
    v->path = piece_cut(&target, '?');
    Show path = {0};
    int fine = web_decode(&path, v->path, 0);
    // a ".." has no meaning here, and would be dangerous in a program that uses the path to find a file
    for (size_t i = 0, from = 0; i <= path.len; i++) {
        if (i < path.len && ((unsigned char)path.p[i] < 32 || path.p[i] == 127)) fine = 0;
        if (i < path.len && path.p[i] != '/' && path.p[i] != '\\') continue;
        if (i - from == 2 && path.p[from] == '.' && path.p[from + 1] == '.') fine = 0;
        from = i + 1;
    }
    free(path.p);
    if (!fine) return "This address is broken.";
    v->path = visitor_mark(v, v->path);
    v->query = visitor_mark(v, target);

    int hosts = 0, sizes = 0, chunked = 0, form = 0, r;
    char border[70];
    size_t border_n = 0;
    while ((r = web_line(&all, &name, &value)) > 0) {
        if (piece_is(name, "host")) {
            hosts++;
            if (!s->everybody && !host_is_here(value)) {
                *status = 403;
                return "This site is only for its own computer.";
            }
        } else if (piece_is(name, "content-length")) {
            size_t n = 0;
            for (size_t i = 0; i < value.n; i++) {
                if (value.p[i] < '0' || value.p[i] > '9') return "The size of this request is broken.";
                if (n >> 50 == 0) n = n * 10 + (size_t)(value.p[i] - '0');
            }
            if (!value.n || (sizes++ && n != v->body)) return "The size of this request is broken.";
            v->body = n;
        } else if (piece_is(name, "transfer-encoding")) {
            if (chunked++ || first.p[7] == '0') return "This request is broken.";
            if (!piece_is(value, "chunked")) {
                *status = 501;
                return "This site doesn't know this way to send a request.";
            }
        } else if (piece_is(name, "content-type")) {
            form = piece_is(piece_trim(piece_cut(&value, ';')), "multipart/form-data");
            Show word = {0};
            while (form && form_word(&value, &name, &word))
                if (piece_is(name, "boundary") && word.len <= sizeof border) memcpy(border, word.p, border_n = word.len);
            free(word.p);
        } else if (piece_is(name, "expect")) *expects = piece_is(value, "100-continue");
        else if (piece_is(name, "connection"))
            while (value.n) {
                Piece one = piece_trim(piece_cut(&value, ','));
                if (piece_is(one, "close")) v->keep = 0, old = 0;
                if (piece_is(one, "keep-alive") && old) v->keep = 1;
            }
    }
    if (r < 0) return "One of the headers is broken.";
    if (hosts > 1 || (!hosts && first.p[7] == '1')) return "This request needs one Host.";
    if (chunked && sizes) return "This request is broken."; // two sizes: somebody else could understand it in another way
    if (form && !border_n) return "This form is broken.";
    int64_t max = form || s->max < (int64_t)BODY_MAX ? s->max : (int64_t)BODY_MAX;
    if ((int64_t)v->body > max) {
        *status = 413;
        return "This is too big for this site.";
    }
    if (form || chunked) {
        v->big = body_new((int64_t)v->body, chunked, max, (Piece){border, border_n});
        v->body = 0;
    }
    return NULL;
}
#ifdef HTTPS
static int file_inside(Text *folder, Piece name, int *kind, int64_t *size, uint64_t *changed);
// Who came without https goes to the same page with it. Only one thing is answered here: the proof that
// programs like certbot put in the folder .well-known/acme-challenge, to get a certificate for this site.
static void visitor_move(Site *s, Visitor *v) {
    static const char place[] = "/.well-known/acme-challenge/";
    size_t place_n = sizeof place - 1;
    Piece path = visitor_piece(v, v->path), query = visitor_piece(v, v->query), all = visitor_piece(v, v->lines), k, x, host = {0};
    v->keep = 0;
    v->late = v->body || v->big;
    if (path.n > place_n && !memcmp(path.p, place, place_n)) {
        Piece name = {path.p + place_n, path.n - place_n};
        int fine = 1, kind = 0;
        for (size_t i = 0; i < name.n; i++) fine &= name.p[i] == '_' || name.p[i] == '-' || is_token((Piece){name.p + i, 1}) && !strchr("!#$%&'*+.^`|~", name.p[i]);
        int64_t size;
        uint64_t changed;
        int fd = fine ? file_inside(t_new(place + 1, place_n - 2), name, &kind, &size, &changed) : -1;
        if (fd >= 0) {
            char b[4096];
            int64_t n = read(fd, b, sizeof b);
            close(fd);
            if (n < 0) n = 0;
            visitor_head(v, 200, "text/plain", 10, "", 0, n);
            if (!v->head_only) sh(&v->out, b, (size_t)n);
            visitor_send(v);
            return;
        }
    }
    while (web_line(&all, &k, &x) > 0)
        if (piece_is(k, "host")) host = x;
    size_t n = host.n;
    while (n && host.p[n - 1] >= '0' && host.p[n - 1] <= '9') n--;
    if (n && host.p[n - 1] == ':') host.n = n - 1;
    int fine = host.n > 0;
    for (size_t i = 0; i < host.n; i++) fine &= is_token((Piece){host.p + i, 1}) ? !strchr("!#$%&'*+^`|~", host.p[i]) : strchr("[]:", host.p[i]) != NULL;
    if (!fine) {
        visitor_refuse(v, 400, "This request needs a correct Host.");
        return;
    }
    Show to = {0};
    char b[16];
    SH(&to, "Location: https://");
    sh(&to, host.p, host.n);
    if (nets[s->net].port != 443) sh(&to, b, (size_t)snprintf(b, sizeof b, ":%d", nets[s->net].port));
    sh(&to, path.p, path.n);
    if (query.n) SH(&to, "?");
    sh(&to, query.p, query.n);
    SH(&to, "\r\n");
    // a browser remembers a 301 for a long time: only for real sites
    visitor_head(v, s->everybody ? 301 : 302, "text/plain", 10, to.p, to.len, 0);
    free(to.p);
    visitor_send(v);
}
static void visitor_hello(Site *s, Visitor *v) { // never waits: it goes on when the visitor says more
    if (!v->tls) {
        char c;
        int n = (int)recv(v->s, &c, 1, MSG_PEEK);
        if (n < 0 && (SOCK_WOULD_WAIT || SOCK_INTERRUPTED)) return;
        if (n == 1 && c >= 'A' && c <= 'Z') { // GET / HTTP/1.1: a browser without https
            visitor_is(v, V_READING, 10);
            return;
        }
        if (n != 1 || c != 22 || !(v->tls = https_new(s->keys, v->s, sock_put, sock_take))) {
            visitor_close(v);
            return;
        }
    }
    int r = https_hello(v->tls);
    v->want_write = r == 2;
    if (r > 0) return;
    if (!r) {
        visitor_is(v, V_READING, 30);
        v->more = 1;
        return;
    }
    shutdown(v->s, 1); // closing at once could destroy the message that says why
    visitor_is(v, V_LEAVING, 2);
}
#endif
static int visitor_look(Site *s, Visitor *v) { // is there a whole request?
    v->fresh = 0;
    double now = now_seconds();
    if (!v->head) {
        size_t skip = 0;
        while (!v->looked && skip < v->len && (v->in[skip] == '\r' || v->in[skip] == '\n')) skip++;
        if (skip) memmove(v->in, v->in + skip, v->len -= skip);
        for (char *q; !v->head && (q = v->looked < v->len ? memchr(v->in + v->looked, '\n', v->len - v->looked) : NULL);) {
            size_t i = (size_t)(q - v->in) + 1;
            if (i < v->len && v->in[i] == '\n') v->head = i + 1;
            else if (i + 1 < v->len && v->in[i] == '\r' && v->in[i + 1] == '\n') v->head = i + 2;
            else if (i == v->len || (i + 1 == v->len && v->in[i] == '\r')) break;
            v->looked = i;
        }
        if (v->head) {
            int status, expects = 0;
            const char *why = visitor_head_in(s, v, &status, &expects);
            if (why) {
                visitor_refuse(v, status, why);
                return 0;
            }
#ifdef HTTPS
            if (s->keys && !v->tls) {
                visitor_move(s, v);
                return 0;
            }
#endif
            if (expects && (v->big ? v->len == v->head : v->len < v->head + v->body) && visitor_put(v, "HTTP/1.1 100 Continue\r\n\r\n", 25) != 25) {
                visitor_close(v);
                return 0;
            }
            v->until = now + 60;
        } else if (v->len >= HEAD_MAX) {
            visitor_refuse(v, 431, "The start of this request is too long.");
            return 0;
        }
    }
    if (v->big && !v->big->done) {
        size_t n = v->len - v->head;
        int status;
        const char *why = body_add(v->big, v->in + v->head, &n, &status);
        v->len = v->head + n;
        if (why) {
            visitor_refuse(v, status, why);
            return 0;
        }
        // a big file has the time that it needs, but nobody stays by sending almost nothing
        double slow = v->big->begun + 60 + (double)v->big->got / 20000;
        v->until = now + 60 < slow ? now + 60 : slow;
    }
    if (v->head && (v->big ? v->big->done : v->len >= v->head + v->body)) return 1;
    if (v->gone) visitor_close(v);
    else if (now > v->until) visitor_refuse(v, 408, "This request takes too long.");
    return 0;
}
static void visitor_read(Visitor *v) { // takes what has arrived
#ifdef HTTPS
    v->more = 0;
#endif
    for (;;) {
        size_t max = !v->head ? HEAD_MAX : v->head + (v->big ? 65536 : v->body);
        if (v->len == v->cap) {
            size_t cap = v->cap ? v->cap * 2 : 4096;
            if (cap > max) cap = max;
            if (cap <= v->cap) { // enough for now
#ifdef HTTPS
                v->more = v->tls != NULL;
#endif
                break;
            }
            if (cap > 65536 && held + cap - v->cap > HELD_MAX) {
                visitor_refuse(v, 503, "This site is busy, please try again later.");
                return;
            }
            v->in = realloc(v->in, cap);
            if (!v->in) out_of_memory();
            held += cap - v->cap;
            v->cap = cap;
        }
        size_t room = v->cap - v->len;
        int64_t n = visitor_take(v, v->in + v->len, room);
        if (n > 0) {
            if (!v->len) v->until = now_seconds() + 10;
            v->len += (size_t)n;
            v->fresh = 1;
#ifdef HTTPS
            if (v->tls) continue; // it gives one small packet at a time
#endif
            if ((size_t)n == room) continue;
            break;
        }
        if (n == -1) break;
        if (n < 0) {
            visitor_close(v);
            return;
        }
        v->gone = v->fresh = 1;
        break;
    }
}

static void site_end(Site *s);
static void site_end_all(void) {
    for (int i = 0; i < site_count; i++)
        if (sites[i].net >= 0) site_end(&sites[i]);
}
static int64_t site_open(int64_t port, uint8_t everybody, int64_t max_mb, int line) {
    if (max_mb < 1 || max_mb > 1000000) fail(line, "max_mb is a number from 1 to 1000000, not %lld", (long long)max_mb);
#ifndef _WIN32
    struct rlimit r; // a Mac only allows 256 connections if nobody asks for more
    if (!getrlimit(RLIMIT_NOFILE, &r) && r.rlim_cur < 2048) {
        r.rlim_cur = r.rlim_max < 2048 ? r.rlim_max : 2048;
        setrlimit(RLIMIT_NOFILE, &r);
    }
#endif
    int net = (int)net_listen(everybody ? &t_empty : t_new("127.0.0.1", 9), port, line);
    if (!site_count) atexit(site_end_all);
    sites = realloc(sites, (size_t)(site_count + 1) * sizeof *sites);
    if (!sites) out_of_memory();
    sites[site_count] = (Site){.net = net, .everybody = everybody, .max = max_mb << 20};
#ifdef HTTPS
    sites[site_count].http = -1;
#endif
    return site_count++;
}
static Site *site_get(int64_t i, int line) {
    if (i < 0 || i >= site_count || sites[i].net < 0) fail(line, "this site was closed");
    return &sites[i];
}
static int64_t site_port(int64_t i, int line) { return net_port(site_get(i, line)->net, line); }

static Visitor *site_room(Site *s) { // for one more; when it is full, the oldest one leaves
    Visitor *old = NULL;
    for (int i = 0; i < s->count; i++) {
        Visitor *v = &s->list[i];
        if (!v->state) return v;
        if (!old || v->since < old->since) old = v;
    }
    if (s->count == VISITORS_MAX) {
        visitor_close(old);
        return old;
    }
    int n = s->count ? s->count * 2 : 16;
    if (n > VISITORS_MAX) n = VISITORS_MAX;
    s->list = realloc(s->list, (size_t)n * sizeof *s->list);
    s->polls = realloc(s->polls, (size_t)(n + 2) * sizeof *s->polls);
    if (!s->list || !s->polls) out_of_memory();
    memset(s->list + s->count, 0, (size_t)(n - s->count) * sizeof *s->list);
    int at = s->count;
    s->count = n;
    return &s->list[at];
}
static void site_welcome(Site *s, int net) {
    for (int k = 0; k < 64; k++) {
        struct sockaddr_storage a;
        socklen_t z = sizeof a;
        Sock c = accept(nets[net].s, (struct sockaddr *)&a, &z);
        if (c == NO_SOCK) {
            if (!SOCK_WOULD_WAIT && !SOCK_INTERRUPTED) wait_seconds(0.02); // the system has no room for more: let some leave
            return;
        }
        net_setup(c, 1);
        Visitor *v = site_room(s);
        v->s = c;
        v->file = -1;
        int port;
        net_address((struct sockaddr *)&a, z, v->host, &port);
        visitor_is(v, V_READING, 30);
#ifdef HTTPS
        if (s->keys && net == s->net) visitor_is(v, V_HELLO, 10);
#endif
    }
}
#ifdef HTTPS
static int show_same(Show *a, Show *b) { return a->len == b->len && (!a->len || !memcmp(a->p, b->p, a->len)); }
static int keys_read(const char *name, Show *s) { // with a 0 at the end
    FILE *f = file_open(t_new(name, strlen(name)), "rb");
    if (!f) return 0;
    char b[65536];
    size_t n = fread(b, 1, sizeof b, f);
    int fine = n < sizeof b && !ferror(f);
    fclose(f);
    sh(s, b, n);
    sh(s, "", 1);
    return fine;
}
// The certificate and its key, from the files; nothing more when they are the same as in `old`.
// 0 when they are fine; the numbers are those of https_keys, and -1: the same.
static int site_keys(Site *s, void **keys, Show *all, Show *old) {
    if (!keys_read(s->crt, all)) return 1;
    size_t n = all->len;
    if (!keys_read(s->key, all)) return 2;
    if (show_same(all, old)) return -1;
    if (memchr(all->p, 0, n - 1)) return 1; // the texts for Mbed TLS end at the first 0
    if (memchr(all->p + n, 0, all->len - n - 1)) return 2;
    return https_keys(keys, all->p, n, all->p + n, all->len - n);
}
static void warn(const char *what, const char *name) {
    char b[1024];
    snprintf(b, sizeof b, what, name);
    translate('.', b, sizeof b);
    out_flush();
    fprintf(stderr, "%s\n", b);
}
// A certificate lives for some weeks, then another one takes its place in the same files. The visitors
// who are there keep the old one, the next ones get the new one.
static void site_renew(Site *s) {
    double now = now_seconds();
    if (!s->keys || (now >= s->checked && now < s->checked + 5)) return;
    s->checked = now;
    Show all = {0};
    void *keys = NULL;
    int bad = site_keys(s, &keys, &all, &s->now);
    if (bad < 0) {
        s->bad = s->told = 0;
        free(all.p);
        return;
    }
    if (!bad) {
        https_keys_free(s->keys);
        s->keys = keys;
        free(s->now.p);
        s->now = all;
        s->bad = s->told = 0;
        return;
    }
    // perhaps somebody is writing them now: only a second time with the same text is a mistake
    int same = s->bad && show_same(&all, &s->next);
    s->bad = 1;
    free(s->next.p);
    s->next = all;
    if (same && !s->told) warn("the new certificate in \"%s\" doesn't work, the site goes on with the old one", s->crt);
    s->told = (uint8_t)same;
}
static char *path_copy(Text *t) {
    char *p = calloc(1, (size_t)t->len + 1);
    if (!p) out_of_memory();
    memcpy(p, t->data, (size_t)t->len);
    return p;
}
static void keys_write(Text *path, const char *text, int secret, int line) {
#ifndef _WIN32
    if (secret) { // only for its owner, from the first instant
        PathChar *p = sys_path(path);
        int f = open(p, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
        free(p);
        if (f >= 0) close(f);
    }
#endif
    (void)secret;
    write_file(path, t_new(text, strlen(text)), "wb", line);
}
// From here on, this site only speaks https. Without a certificate, it makes one for this computer.
static void site_https(int64_t i, Text *crt, Text *key, int64_t redirect, int line) {
    Site *s = site_get(i, line);
    int make = !crt->len;
    if (make) crt = t_new("localhost.crt", 13), key = t_new("localhost.key", 13);
    if (!key->len) key = crt; // both can be in the same file
    if (memchr(crt->data, 0, (size_t)crt->len) || memchr(key->data, 0, (size_t)key->len)) fail(line, "the name of this file is broken");
    s->crt = path_copy(crt);
    s->key = path_copy(key);
    int bad = 0;
    for (int again = make; ; again = 0) {
        int there = path_kind(crt) == 1 && path_kind(key) == 1;
        if (there || !make) {
            read_file(crt, line); // says it if the file is not there
            read_file(key, line);
            s->now.len = 0;
            bad = site_keys(s, &s->keys, &s->now, &s->next);
        }
        // ours is made again before it ends
        if (!again || (there && (bad || !https_ours(s->keys) || !https_ends(s->keys, 7)))) break;
        if (!there && (path_kind(crt) || path_kind(key))) fail(line, "\"localhost.crt\" and \"localhost.key\" go together: delete the one that is alone");
        https_keys_free(s->keys);
        s->keys = NULL;
        char c[4096], k[4096];
        if (!https_make(c, k, sizeof c)) fail(line, "can't make a certificate");
        keys_write(key, k, 1, line);
        keys_write(crt, c, 0, line);
        memset(k, 0, sizeof k);
    }
    int cn = (int)(crt->len > 200 ? 200 : crt->len), kn = (int)(key->len > 200 ? 200 : key->len);
    if (bad == 1) fail(line, "\"%.*s\" is not a certificate that can be used here (it must start with -----BEGIN CERTIFICATE-----)", cn, crt->data);
    if (bad == 2) fail(line, "\"%.*s\" is not the key of a certificate (it must have a line -----BEGIN PRIVATE KEY-----)", kn, key->data);
    if (bad == 3) fail(line, "the key \"%.*s\" has a password, and the site can't ask for it: save it without one", kn, key->data);
    if (bad == 4) fail(line, "the key \"%.*s\" is not the one of the certificate \"%.*s\"", kn, key->data, cn, crt->data);
    if (bad) fail(line, "can't start https on this computer");
    if (https_ends(s->keys, 0)) warn("the certificate in \"%s\" is too old, browsers will refuse it", s->crt);
    s->checked = now_seconds();
    if (redirect) {
        int door = (int)net_listen(s->everybody ? &t_empty : t_new("127.0.0.1", 9), redirect, line);
        s->http = door;
    }
}
#endif
// Waits for some news from anybody, and does what doesn't need the program.
static void site_wait(Site *s, double until) {
    struct pollfd *p = s->polls, alone[2];
    if (!p) p = alone;
    int n = 1;
    p[0] = (struct pollfd){.fd = nets[s->net].s, .events = POLLIN};
#ifdef HTTPS
    if (s->http >= 0) p[n++] = (struct pollfd){.fd = nets[s->http].s, .events = POLLIN};
#endif
    int first = n;
    for (int i = 0; i < s->count; i++) {
        Visitor *v = &s->list[i];
        if (!v->state) continue;
        if (v->fresh) until = 0; // it already has another request for us
        if (until < 0 || v->until < until) until = v->until;
        p[n] = (struct pollfd){.fd = v->s, .events = v->state == V_SENDING ? POLLOUT : POLLIN};
#ifdef HTTPS
        if (v->state == V_READING && v->more) until = 0;
        if (v->state == V_HELLO && v->want_write) p[n].events = POLLOUT;
#endif
        n++;
    }
    net_wait(p, n, until);
    double now = now_seconds();
    for (int i = 0, k = first; k < n; i++) {
        Visitor *v = &s->list[i];
        if (!v->state) continue;
        int news = p[k++].revents != 0;
#ifdef HTTPS
        news |= v->state == V_READING && v->more;
#endif
        if (!news) {
            if (now <= v->until || v->fresh) continue;
            if (v->state == V_READING && v->len) visitor_refuse(v, 408, "This request takes too long.");
            else visitor_close(v);
        } else if (v->state == V_READING) visitor_read(v);
        else if (v->state == V_SENDING) visitor_send(v);
#ifdef HTTPS
        else if (v->state == V_HELLO) visitor_hello(s, v);
#endif
        else {
            char b[65536];
            int64_t got = recv(v->s, b, sizeof b, 0);
            if (now > v->until || !got || (got < 0 && !SOCK_WOULD_WAIT && !SOCK_INTERRUPTED)) visitor_close(v);
        }
    }
#ifdef HTTPS
    if (p[0].revents || (first > 1 && p[1].revents)) site_renew(s);
    int other = first > 1 && p[1].revents ? s->http : -1; // before the list moves
#endif
    if (p[0].revents) site_welcome(s, s->net);
#ifdef HTTPS
    if (other >= 0) site_welcome(s, other);
#endif
}
// With `coli watch`, the program starts again when one of its files changes: the pages that are open ask
// all the time who answers, and load themselves again when it is another one.
#define WATCH_PLACE "/~colibri-watch"
static int site_watched(void) {
    static int yes = -1;
    if (yes < 0) yes = getenv("COLIBRI_WATCH") != NULL;
    return yes;
}
static int watch_answer(Visitor *v) {
    static char number[24];
    if (!site_watched() || !piece_is(visitor_piece(v, v->path), WATCH_PLACE)) return 0;
    if (!number[0]) snprintf(number, sizeof number, "%.0f", now_seconds() * 1000);
    visitor_head(v, 200, "text/plain", 10, "Cache-Control: no-store\r\n", 25, (int64_t)strlen(number));
    if (!v->head_only) sh(&v->out, number, strlen(number));
    visitor_send(v);
    return 1;
}
// An answer that is all there.
static void visitor_answer(Visitor *v, int status, const char *type, size_t type_n, const char *more, size_t more_n, const char *body, size_t n) {
    static const char again[] = "<script>{let was;setInterval(async()=>{try{const now=await(await fetch('" WATCH_PLACE "')).text();if(was&&was!==now)location.reload();was=now}catch{}},400)}</script>";
    int page = site_watched() && type_n >= 9 && !memcmp(type, "text/html", 9);
    visitor_head(v, status, type, type_n, more, more_n, (int64_t)(n + (page ? sizeof again - 1 : 0)));
    if (v->head_only || status == 204 || status == 304) return;
    sh(&v->out, body, n);
    if (page) SH(&v->out, again);
}
static uint8_t site_next(int64_t i, double seconds, int line) { // 0: nothing came in time
    Site *s = site_get(i, line);
    double until = net_until(seconds);
    for (int last = 0;;) {
        while (s->turn < s->count) {
            Visitor *v = &s->list[s->turn++];
            if (v->state != V_READING || !v->fresh || !visitor_look(s, v)) continue;
            visitor_is(v, V_ASKED, 0);
            if (watch_answer(v)) continue;
            s->asked = s->turn - 1;
            return 1;
        }
        // everybody had a turn
        if (last) return 0;
        last = until >= 0 && now_seconds() >= until;
        site_wait(s, until);
        s->turn = 0;
    }
}
static Visitor *site_asked(int64_t i, int line) { // who waits for the answer
    Site *s = site_get(i, line);
    if (s->asked >= s->count || s->list[s->asked].state != V_ASKED) fail(line, "nobody asked for this page");
    return &s->list[s->asked];
}
static Text *site_part(int64_t i, int64_t what, int line) {
    Visitor *v = site_asked(i, line);
    Piece a = what == 0 ? v->method : what == 1 ? v->path : what == 2 ? v->query : v->lines;
    a = visitor_piece(v, a);
    if (what == 0 && v->head_only) return t_new("GET", 3); // the same work, only the sending changes
    if (what == 1) return web_decoded(a, 0);
    if (what == 4) return v->big ? t_new(v->big->text.p, v->big->text.len) : t_new(v->in + v->head, v->body);
#ifdef HTTPS
    if (what == 6 && v->tls) return t_new("https", 5);
#endif
    if (what == 6) return t_new("http", 4);
    if (what == 5) return t_new(v->host, strlen(v->host));
    return t_new(a.p, a.n);
}
static void site_answer(int64_t i, int64_t status, Text *type, Text *more, Text *body, int line) {
    Visitor *v = site_asked(i, line);
    if (status < 200 || status > 599) fail(line, "the status of an answer goes from 200 to 599, not %lld", (long long)status);
    for (int64_t k = 0; k < type->len; k++)
        if ((unsigned char)type->data[k] < 32) fail(line, "this type has a letter that can't be in it");
    visitor_answer(v, (int)status, type->data, (size_t)type->len, more->data, (size_t)more->len, body->data, (size_t)body->len);
    visitor_send(v);
}
// Files of a folder. The names come from strangers: only plain ones, one folder after the other, never
// through a link, so that nobody can get out of the folder.
static const char *file_type(const char *name, size_t n) {
    static const char *const all[][2] = {{"html", "text/html; charset=utf-8"}, {"htm", "text/html; charset=utf-8"}, {"css", "text/css; charset=utf-8"}, {"js", "text/javascript; charset=utf-8"}, {"mjs", "text/javascript; charset=utf-8"}, {"json", "application/json"}, {"txt", "text/plain; charset=utf-8"}, {"md", "text/plain; charset=utf-8"}, {"csv", "text/csv; charset=utf-8"}, {"xml", "application/xml"}, {"svg", "image/svg+xml"}, {"png", "image/png"}, {"jpg", "image/jpeg"}, {"jpeg", "image/jpeg"}, {"gif", "image/gif"}, {"webp", "image/webp"}, {"avif", "image/avif"}, {"bmp", "image/bmp"}, {"ico", "image/x-icon"}, {"mp3", "audio/mpeg"}, {"wav", "audio/wav"}, {"ogg", "audio/ogg"}, {"m4a", "audio/mp4"}, {"mp4", "video/mp4"}, {"webm", "video/webm"}, {"mov", "video/quicktime"}, {"pdf", "application/pdf"}, {"zip", "application/zip"}, {"wasm", "application/wasm"}, {"woff", "font/woff"}, {"woff2", "font/woff2"}, {"ttf", "font/ttf"}, {"otf", "font/otf"}};
    size_t dot = n;
    while (dot && name[dot - 1] != '.') dot--;
    for (size_t i = 0; dot && i < sizeof all / sizeof *all; i++)
        if (piece_is((Piece){name + dot, n - dot}, all[i][0])) return all[i][1];
    return "application/octet-stream";
}
static int file_name_ok(Piece a) {
    if (!a.n || a.n > 200 || a.p[0] == '.') return 0; // hidden files stay hidden, and .. too
    for (size_t i = 0; i < a.n; i++)
        if ((unsigned char)a.p[i] < 32 || strchr("\\:*?\"<>|", a.p[i])) return 0;
    if (a.p[a.n - 1] == '.' || a.p[a.n - 1] == ' ') return 0;
    // Windows has devices under these names, in every folder
    size_t n = 0;
    while (n < a.n && a.p[n] != '.') n++;
    while (n && a.p[n - 1] == ' ') n--;
    Piece base = {a.p, n};
    static const char *const devices[] = {"con", "prn", "aux", "nul", "conin$", "conout$"};
    for (int i = 0; i < 6; i++)
        if (piece_is(base, devices[i])) return 0;
    if (n >= 4 && (piece_is((Piece){a.p, 3}, "com") || piece_is((Piece){a.p, 3}, "lpt")) && (n == 4 || (unsigned char)a.p[3] >= 128)) return 0;
    return 1;
}
#ifdef _WIN32
static wchar_t *file_real(HANDLE h) { // its full name, without links and short names; to be freed
    DWORD n = GetFinalPathNameByHandleW(h, NULL, 0, 0);
    wchar_t *p = n ? calloc((size_t)n + 1, sizeof *p) : NULL;
    if (p && GetFinalPathNameByHandleW(h, p, n + 1, 0) > n) p[0] = 0;
    return p;
}
#endif
// Opens folder/name. -1: not there, or not allowed. *kind: 1 a file, 2 a folder (and then the result is -1 too).
static int file_inside(Text *folder, Piece name, int *kind, int64_t *size, uint64_t *changed) {
    *kind = 0;
    for (Piece rest = name;;) {
        Piece one = piece_cut(&rest, '/');
        if (!file_name_ok(one)) return -1;
        if (rest.p == one.p + one.n) break; // that was the last one
    }
#ifdef _WIN32
    PathChar *top = sys_path(folder);
    HANDLE d = CreateFileW(top, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
    free(top);
    if (d == INVALID_HANDLE_VALUE) return -1;
    wchar_t *base = file_real(d);
    CloseHandle(d);
    Text *t = t_new(name.p, name.n);
    PathChar *sub = sys_path(t);
    int fd = -1;
    size_t n = base ? wcslen(base) : 0, m = wcslen(sub);
    wchar_t *want = n ? calloc(n + m + 2, sizeof *want) : NULL;
    if (want) {
        memcpy(want, base, n * sizeof *want);
        if (want[n - 1] != L'\\') want[n++] = L'\\';
        for (size_t i = 0; i < m; i++) want[n + i] = sub[i] == L'/' ? L'\\' : sub[i];
        HANDLE h = CreateFileW(want, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
        if (h != INVALID_HANDLE_VALUE) {
            wchar_t *real = file_real(h);
            BY_HANDLE_FILE_INFORMATION i;
            if (real && GetFileType(h) == FILE_TYPE_DISK && CompareStringOrdinal(real, -1, want, -1, TRUE) == CSTR_EQUAL && GetFileInformationByHandle(h, &i)) {
                *kind = i.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY ? 2 : 1;
                *size = (int64_t)((uint64_t)i.nFileSizeHigh << 32 | i.nFileSizeLow);
                *changed = (uint64_t)i.ftLastWriteTime.dwHighDateTime << 32 | i.ftLastWriteTime.dwLowDateTime;
                if (*kind == 1) fd = _open_osfhandle((intptr_t)h, _O_RDONLY | _O_BINARY);
            }
            free(real);
            if (fd < 0) CloseHandle(h);
        }
    }
    free(base);
    free(sub);
    free(want);
    return fd;
#else
    PathChar *top = sys_path(folder);
    int fd = open(top, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    free(top);
    for (Piece rest = name; fd >= 0;) {
        char b[256];
        Piece one = piece_cut(&rest, '/');
        memcpy(b, one.p, one.n);
        b[one.n] = 0;
        int last = rest.p == one.p + one.n;
        int next = openat(fd, b, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC | (last ? 0 : O_DIRECTORY));
        close(fd);
        fd = next;
        if (last) break;
    }
    struct stat s;
    if (fd < 0) return -1;
    if (!fstat(fd, &s)) *kind = S_ISREG(s.st_mode) ? 1 : S_ISDIR(s.st_mode) ? 2 : 0;
    if (*kind != 1) {
        close(fd);
        return -1;
    }
    *size = s.st_size;
#ifdef __APPLE__
    *changed = (uint64_t)s.st_mtimespec.tv_sec * 1000000000u + (uint64_t)s.st_mtimespec.tv_nsec;
#else
    *changed = (uint64_t)s.st_mtim.tv_sec * 1000000000u + (uint64_t)s.st_mtim.tv_nsec;
#endif
    return fd;
#endif
}
static int64_t file_number(Piece a) { // -1: not a number
    int64_t n = 0;
    if (!a.n || a.n > 18) return -1;
    for (size_t i = 0; i < a.n; i++) {
        if (a.p[i] < '0' || a.p[i] > '9') return -1;
        n = n * 10 + (a.p[i] - '0');
    }
    return n;
}
// Answers with the file of `folder` that has this path, if there is one. `place` ends with a /.
static uint8_t site_file(int64_t i, Text *folder, Text *place, Text *path, int line) {
    Visitor *v = site_asked(i, line);
    if (!t_starts(path, place)) return 0;
    Show name = {0}, more = {0};
    sh(&name, path->data + place->len, (size_t)(path->len - place->len));
    if (!name.len || name.p[name.len - 1] == '/') SH(&name, "index.html");
    int kind;
    int64_t size = 0;
    uint64_t changed = 0;
    Piece what = {name.p, name.len};
    int fd = file_inside(folder, what, &kind, &size, &changed);
    if (kind == 2) { // the links of a page need the / at the end of its folder
        SH(&more, "Location: ");
        Piece raw = visitor_piece(v, v->path);
        sh(&more, raw.p, raw.n);
        SH(&more, "/\r\n");
        visitor_head(v, 301, "text/plain", 10, more.p, more.len, 0);
    }
    if (fd >= 0) {
        const char *type = file_type(name.p, name.len);
        char tag[48], b[120];
        size_t tag_n = (size_t)snprintf(tag, sizeof tag, "\"%llx-%llx\"", (unsigned long long)size, (unsigned long long)changed);
        sh(&more, b, (size_t)snprintf(b, sizeof b, "ETag: %s\r\nCache-Control: no-cache\r\nAccept-Ranges: bytes\r\n", tag));
        int64_t from = 0, to = size - 1;
        int status = 200, r, known = 0, same = 1; // same: the part it wants is of this version of the file
        Piece range = {0}, all = visitor_piece(v, v->lines), k, x;
        while ((r = web_line(&all, &k, &x)) > 0) {
            if (piece_is(k, "if-none-match")) known = mem_find(x.p, x.n, tag, tag_n) != NULL;
            else if (piece_is(k, "if-range")) same = x.n == tag_n && !memcmp(x.p, tag, tag_n);
            else if (piece_is(k, "range")) range = x;
        }
        if (known) status = 304;
        else if (range.n > 6 && same && !memcmp(range.p, "bytes=", 6) && !memchr(range.p, ',', range.n)) {
            range.p += 6;
            range.n -= 6;
            Piece a = piece_trim(piece_cut(&range, '-'));
            int64_t x1 = file_number(a), x2 = file_number(piece_trim(range));
            if (x1 >= 0 && (x2 >= x1 || !range.n)) status = 206, from = x1, to = range.n && x2 < size ? x2 : size - 1;
            else if (!a.n && x2 >= 0) status = 206, from = x2 < size ? size - x2 : 0;
            if (status == 206 && from > to) {
                status = 416;
                sh(&more, b, (size_t)snprintf(b, sizeof b, "Content-Range: bytes */%lld\r\n", (long long)size));
            } else if (status == 206) sh(&more, b, (size_t)snprintf(b, sizeof b, "Content-Range: bytes %lld-%lld/%lld\r\n", (long long)from, (long long)to, (long long)size));
        }
        int64_t left = status == 200 || status == 206 ? to - from + 1 : 0;
        char *whole = status == 200 && size < 10 << 20 && site_watched() && !memcmp(type, "text/html", 9) ? malloc((size_t)size + 1) : NULL;
        int64_t n = 0, got;
        while (whole && n < size && (got = read(fd, whole + n, (unsigned)(size - n))) > 0) n += got;
        if (whole) visitor_answer(v, status, type, strlen(type), more.p, more.len, whole, (size_t)n);
        else visitor_head(v, status, type, strlen(type), more.p, more.len, left);
        free(whole);
        v->file = fd;
        v->left = v->head_only || whole ? 0 : left;
#ifdef _WIN32
        if (from) _lseeki64(fd, from, SEEK_SET);
#else
        if (from) lseek(fd, from, SEEK_SET);
#endif
    }
    free(name.p);
    free(more.p);
    if (fd < 0 && kind != 2) return 0;
    visitor_send(v);
    return 1;
}
// The name that a stranger gave to a file, without anything that could do harm: in a path, in an
// address, in a page, in a command, on another system.
static Text *safe_name(Piece a) {
    static const char *const run[] = {"htm", "html", "xhtml", "xht", "shtml", "mhtml", "svg", "svgz", "xml", "xsl", "js", "mjs", "css", "wasm", "php", "phtml", "cgi", "asp", "aspx", "jsp", "coli"};
    Text *t = web_clean(a.p, a.n);
    Show s = {0};
    for (int64_t i = 0; i < t->len;) {
        unsigned char c = (unsigned char)t->data[i];
        int64_t k = c < 0x80 ? 1 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : 4;
        const char *p = t->data + i;
        i += k;
        if (c == '/' || c == '\\') s.len = 0; // only the end of a path
        // letters of the whole world, but not what is invisible or turns the writing around
        else if (k == 1 ? (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_' || (c == '.' && s.len)
                        : !(c == 0xC2 || c == 0xEF || (c == 0xE2 && ((unsigned char)p[1] == 0x80 || (unsigned char)p[1] == 0x81)) || (c == 0xF3))) sh(&s, p, (size_t)k);
        else if (s.len && s.p[s.len - 1] != '-') SH(&s, "-");
    }
    while (s.len && (s.p[s.len - 1] == '.' || s.p[s.len - 1] == '-')) s.len--;
    size_t dot = s.len;
    while (dot && s.p[dot - 1] != '.') dot--;
    size_t end = dot && s.len - dot < 16 ? s.len - dot + 1 : 0; // .jpeg stays when the name is cut
    if (s.len > 100) {
        size_t cut = 100 - end;
        while (cut && (s.p[cut] & 0xC0) == 0x80) cut--;
        memmove(s.p + cut, s.p + s.len - end, end);
        s.len = cut + end;
    }
    if (!s.len) SH(&s, "file");
    if (!file_name_ok((Piece){s.p, s.len})) { // the devices of Windows
        Show f = {0};
        SH(&f, "file-");
        sh(&f, s.p, s.len);
        free(s.p);
        s = f;
    }
    Piece last = {s.p + s.len, 0};
    while (last.p > s.p && last.p[-1] != '.') last.p--, last.n++;
    // a browser or a server would start these
    for (size_t i = 0; i < sizeof run / sizeof *run; i++)
        if (last.p > s.p && piece_is(last, run[i])) {
            SH(&s, ".txt");
            break;
        }
    t = t_new(s.p, s.len);
    free(s.p);
    return t;
}
static ListP *site_uploads(int64_t i, int line) { // six texts for each file
    Body *b = site_asked(i, line)->big;
    ListP *l = lP_new(0);
    for (int k = 0; b && k < b->count; k++) {
        Upload *u = &b->uploads[k];
        const char *name = u->words + strlen(u->words) + 1, *type = name + strlen(name) + 1;
        char n[24];
        lP_add(l, web_clean(u->words, strlen(u->words)));
        lP_add(l, t_new(n, (size_t)snprintf(n, sizeof n, "%lld", (long long)u->id)));
        lP_add(l, web_clean(name, strlen(name)));
        lP_add(l, safe_name((Piece){name, strlen(name)}));
        lP_add(l, t_new(n, (size_t)snprintf(n, sizeof n, "%lld", (long long)u->size)));
        lP_add(l, web_clean(type, strlen(type)));
    }
    return l;
}
static Upload *site_upload(int64_t i, int64_t id, int *file, int line) {
    if (!id) fail(line, "nobody sent this file (look first if its size is above 0)");
    Site *s = site_get(i, line);
    Visitor *v = s->asked < s->count ? &s->list[s->asked] : NULL;
    for (int k = 0; v && v->state == V_ASKED && v->big && k < v->big->count; k++)
        if (v->big->uploads[k].id == id) {
            *file = v->big->file;
            return &v->big->uploads[k];
        }
    fail(line, "this file is gone: save it before the answer");
}
static int upload_read(Upload *u, int file, int64_t at, char *b, size_t max) { // 0 at the end, -1: the disk doesn't work
    int64_t left = u->size - at;
    if (left <= 0) return 0;
#ifdef _WIN32
    _lseeki64(file, u->from + at, SEEK_SET);
#else
    lseek(file, u->from + at, SEEK_SET);
#endif
    int n = (int)read(file, b, (unsigned)(left < (int64_t)max ? left : (int64_t)max));
    return n > 0 ? n : -1;
}
static Text *site_file_text(int64_t i, int64_t id, int line) {
    int file, n;
    Upload *u = site_upload(i, id, &file, line);
    char *b = malloc((size_t)u->size + 1);
    if (!b) out_of_memory();
    int64_t at = 0;
    while ((n = upload_read(u, file, at, b + at, 1 << 20)) > 0) at += n;
    if (n < 0) {
        free(b);
        fail(line, "can't read what was sent (%s)", strerror(errno));
    }
    size_t skip = at >= 3 && !memcmp(b, "\xEF\xBB\xBF", 3) ? 3 : 0; // like read_file
    Text *t = t_new(b + skip, (size_t)at - skip);
    free(b);
    return t;
}
static int file_make(Text *path) { // a new one, never over another
    PathChar *p = sys_path(path);
#ifdef _WIN32
    int f = _wopen(p, _O_WRONLY | _O_CREAT | _O_EXCL | _O_BINARY, _S_IREAD | _S_IWRITE);
#else
    int f = open(p, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0666);
#endif
    free(p);
    return f;
}
// The result is where the file is: photo-2.jpg when there was already a photo.jpg.
static Text *site_save(int64_t i, int64_t id, Text *path, uint8_t replace, int line) {
    int from, n;
    Upload *u = site_upload(i, id, &from, line);
    if (!path->len || memchr(path->data, 0, (size_t)path->len)) fail(line, "\"%.*s\" can't be the name of a file", (int)(path->len > 200 ? 200 : path->len), path->data);
    int64_t dot = path->len;
    while (dot && !strchr("./\\", path->data[dot - 1])) dot--;
    dot = dot > 1 && path->data[dot - 1] == '.' && !strchr("/\\", path->data[dot - 2]) ? dot - 1 : path->len;
    Text *name = path;
    int to = replace ? -1 : file_make(path), bad = to < 0 ? errno : 0, kind = path_kind(path);
    if (kind == 2) bad = EISDIR;
    for (int k = 2; to < 0 && k < 120 && (kind == 1 || (replace && !kind)); k++) {
        char b[24];
        int m = snprintf(b, sizeof b, "-%lld", k < 100 ? (long long)k : (long long)random_int(100, 999999999));
        name = t_concat(t_concat(t_new(path->data, (size_t)dot), t_new(b, (size_t)m)), t_new(path->data + dot, (size_t)(path->len - dot)));
        to = file_make(name);
        bad = errno;
        if (to < 0 && !path_kind(name)) break; // not because of its name
    }
    if (to < 0) {
        errno = bad;
        file_fail(path, "write", line);
    }
    char b[65536];
    int64_t at = 0;
    while ((n = upload_read(u, from, at, b, sizeof b)) > 0 && file_put(to, b, (size_t)n)) at += n;
    bad = at < u->size ? errno : 0;
    if (close(to) && !bad) bad = errno;
    if (!bad && replace) {
        PathChar *a = sys_path(name), *z = sys_path(path);
#ifdef _WIN32
        if (!MoveFileExW(a, z, MOVEFILE_REPLACE_EXISTING)) bad = EACCES;
#else
        if (rename(a, z)) bad = errno;
#endif
        free(a);
        free(z);
    }
    if (bad) {
        PathChar *p = sys_path(name);
#ifdef _WIN32
        _wunlink(p);
#else
        unlink(p);
#endif
        free(p);
        errno = bad;
        file_fail(path, "write", line);
    }
    return replace ? path : name;
}
static void site_end(Site *s) { // gives a few seconds to those who are still receiving
    for (double until = now_seconds() + 5; now_seconds() < until;) {
        int n = 0;
        for (int i = 0; i < s->count; i++) {
            Visitor *v = &s->list[i];
            v->keep = 0;
            if (v->state == V_SENDING || v->state == V_LEAVING) n++;
            else if (v->state) visitor_close(v);
        }
        if (!n) break;
        struct pollfd *p = s->polls;
        for (int i = n = 0; i < s->count; i++)
            if (s->list[i].state) p[n++] = (struct pollfd){.fd = s->list[i].s, .events = s->list[i].state == V_SENDING ? POLLOUT : POLLIN};
        net_wait(p, n, until);
        for (int i = 0, k = 0; k < n; i++) {
            Visitor *v = &s->list[i];
            if (!v->state) continue;
            char b[4096];
            if (!p[k++].revents) {
                if (now_seconds() > v->until) visitor_close(v);
            } else if (v->state == V_SENDING) visitor_send(v);
            else if (recv(v->s, b, sizeof b, 0) <= 0) visitor_close(v);
        }
    }
    for (int i = 0; i < s->count; i++)
        if (s->list[i].state) visitor_close(&s->list[i]);
    net_close(s->net, 0);
#ifdef HTTPS
    if (s->http >= 0) net_close(s->http, 0);
    https_keys_free(s->keys);
    free(s->crt);
    free(s->key);
    free(s->now.p);
    free(s->next.p);
#endif
    free(s->list);
    free(s->polls);
    *s = (Site){.net = -1};
}
static void site_close(int64_t i, int line) {
    (void)line;
    if (i >= 0 && i < site_count && sites[i].net >= 0) site_end(&sites[i]);
}
#endif

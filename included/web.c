
// ---------------------------------------------------------------- web (comes after net.c)
// The program `curl` does the work: Windows and Mac have it, and it knows how to stay safe.
#ifndef __wasm__
#ifndef _WIN32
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
// ---------------------------------------------------------------- a site
// `site_next` looks after all the visitors at once and never waits for one of them: the program
// only sees whole requests, one after the other. The limits keep strangers from filling the memory.
#define HEAD_MAX ((size_t)16384)
#define BODY_MAX ((size_t)10 << 20)
#define HELD_MAX ((size_t)200 << 20) // what all of them together have sent
#define VISITORS_MAX 1000
enum { V_FREE, V_READING, V_ASKED, V_SENDING, V_LEAVING };
typedef struct {
    int state;
    Sock s;
    uint8_t keep, gone, fresh; // gone: it won't send more. fresh: something came, not looked at yet
    uint8_t head_only;
    char *in; // its request
    size_t len, cap, looked, head, body; // head and body: their sizes, once the head is complete
    Piece method, path, query, lines; // p counts from `in`: see visitor_piece
    Show out; // our answer: from `at` on
    size_t at;
    int file; // then this file
    int64_t left;
    double since, until;
    char host[64];
} Visitor;
typedef struct {
    int net, count, turn, asked;
    uint8_t everybody;
    Visitor *list;
    struct pollfd *polls;
} Site;
static Site *sites;
static int site_count;
static size_t held;

static void visitor_close(Visitor *v) {
    sock_close(v->s);
    if (v->file >= 0) close(v->file);
    held -= v->cap;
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
        shutdown(v->s, 1);
        visitor_is(v, V_LEAVING, 2);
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
            size_t k = v->out.len - v->at;
            int64_t n = send(v->s, v->out.p + v->at, k > 1 << 20 ? 1 << 20 : k, SOCK_FLAGS);
            if (n > 0) {
                v->at += (size_t)n;
                v->until = 0; // it moves
                continue;
            }
            if (n < 0 && SOCK_INTERRUPTED) continue;
            if (n < 0 && SOCK_WOULD_WAIT) goto later;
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
    } all[] = {{200, "OK"}, {201, "Created"}, {202, "Accepted"}, {204, "No Content"}, {206, "Partial Content"}, {301, "Moved Permanently"}, {302, "Found"}, {303, "See Other"}, {304, "Not Modified"}, {307, "Temporary Redirect"}, {308, "Permanent Redirect"}, {400, "Bad Request"}, {401, "Unauthorized"}, {403, "Forbidden"}, {404, "Not Found"}, {405, "Method Not Allowed"}, {408, "Request Timeout"}, {409, "Conflict"}, {410, "Gone"}, {411, "Length Required"}, {413, "Content Too Large"}, {416, "Range Not Satisfiable"}, {418, "I'm a teapot"}, {422, "Unprocessable Content"}, {429, "Too Many Requests"}, {431, "Request Header Fields Too Large"}, {500, "Internal Server Error"}, {501, "Not Implemented"}, {503, "Service Unavailable"}, {505, "HTTP Version Not Supported"}};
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

    int hosts = 0, sizes = 0, r;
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
                if (n <= BODY_MAX) n = n * 10 + (size_t)(value.p[i] - '0');
            }
            if (!value.n || (sizes++ && n != v->body)) return "The size of this request is broken.";
            v->body = n;
        } else if (piece_is(name, "transfer-encoding")) {
            *status = 411;
            return "This site needs to know the size of a request first (Content-Length).";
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
    if (v->body > BODY_MAX) {
        *status = 413;
        return "This is too big for this site.";
    }
    return NULL;
}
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
            if (expects && v->len < v->head + v->body) send(v->s, "HTTP/1.1 100 Continue\r\n\r\n", 25, SOCK_FLAGS);
            v->until = now + 60;
        } else if (v->len >= HEAD_MAX) {
            visitor_refuse(v, 431, "The start of this request is too long.");
            return 0;
        }
    }
    if (v->head && v->len >= v->head + v->body) return 1;
    if (v->gone) visitor_close(v);
    else if (now > v->until) visitor_refuse(v, 408, "This request takes too long.");
    return 0;
}
static void visitor_read(Visitor *v) { // takes what has arrived
    for (;;) {
        size_t max = v->head ? v->head + v->body : HEAD_MAX;
        if (v->len == v->cap) {
            size_t cap = v->cap ? v->cap * 2 : 4096;
            if (cap > max) cap = max;
            if (cap <= v->cap) break; // enough for now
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
        int64_t n = recv(v->s, v->in + v->len, room > 1 << 20 ? 1 << 20 : room, 0);
        if (n > 0) {
            if (!v->len) v->until = now_seconds() + 10;
            v->len += (size_t)n;
            v->fresh = 1;
            if ((size_t)n == room) continue;
            break;
        }
        if (n < 0 && SOCK_INTERRUPTED) continue;
        if (n < 0 && SOCK_WOULD_WAIT) break;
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
static int64_t site_open(int64_t port, uint8_t everybody, int line) {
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
    sites[site_count] = (Site){.net = net, .everybody = everybody};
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
    s->polls = realloc(s->polls, (size_t)(n + 1) * sizeof *s->polls);
    if (!s->list || !s->polls) out_of_memory();
    memset(s->list + s->count, 0, (size_t)(n - s->count) * sizeof *s->list);
    int at = s->count;
    s->count = n;
    return &s->list[at];
}
static void site_welcome(Site *s) {
    for (int k = 0; k < 64; k++) {
        struct sockaddr_storage a;
        socklen_t z = sizeof a;
        Sock c = accept(nets[s->net].s, (struct sockaddr *)&a, &z);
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
    }
}
// Waits for some news from anybody, and does what doesn't need the program.
static void site_wait(Site *s, double until) {
    struct pollfd *p = s->polls, alone[1];
    if (!p) p = alone;
    int n = 1;
    p[0] = (struct pollfd){.fd = nets[s->net].s, .events = POLLIN};
    for (int i = 0; i < s->count; i++) {
        Visitor *v = &s->list[i];
        if (!v->state) continue;
        if (v->fresh) until = 0; // it already has another request for us
        if (until < 0 || v->until < until) until = v->until;
        p[n++] = (struct pollfd){.fd = v->s, .events = v->state == V_SENDING ? POLLOUT : POLLIN};
    }
    net_wait(p, n, until);
    double now = now_seconds();
    for (int i = 0, k = 1; k < n; i++) {
        Visitor *v = &s->list[i];
        if (!v->state) continue;
        if (!p[k++].revents) {
            if (now <= v->until || v->fresh) continue;
            if (v->state == V_READING && v->len) visitor_refuse(v, 408, "This request takes too long.");
            else visitor_close(v);
        } else if (v->state == V_READING) visitor_read(v);
        else if (v->state == V_SENDING) visitor_send(v);
        else {
            char b[4096];
            int64_t got = recv(v->s, b, sizeof b, 0);
            if (now > v->until || !got || (got < 0 && !SOCK_WOULD_WAIT && !SOCK_INTERRUPTED)) visitor_close(v);
        }
    }
    if (p[0].revents) site_welcome(s);
}
static uint8_t site_next(int64_t i, double seconds, int line) { // 0: nothing came in time
    Site *s = site_get(i, line);
    double until = net_until(seconds);
    for (int last = 0;;) {
        while (s->turn < s->count) {
            Visitor *v = &s->list[s->turn++];
            if (v->state != V_READING || !v->fresh || !visitor_look(s, v)) continue;
            visitor_is(v, V_ASKED, 0);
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
    if (what == 4) return t_new(v->in + v->head, v->body);
    if (what == 5) return t_new(v->host, strlen(v->host));
    return t_new(a.p, a.n);
}
static void site_answer(int64_t i, int64_t status, Text *type, Text *more, Text *body, int line) {
    Visitor *v = site_asked(i, line);
    if (status < 200 || status > 599) fail(line, "the status of an answer goes from 200 to 599, not %lld", (long long)status);
    for (int64_t k = 0; k < type->len; k++)
        if ((unsigned char)type->data[k] < 32) fail(line, "this type has a letter that can't be in it");
    visitor_head(v, (int)status, type->data, (size_t)type->len, more->data, (size_t)more->len, body->len);
    if (!v->head_only && status != 204 && status != 304) sh(&v->out, body->data, (size_t)body->len);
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
        visitor_head(v, status, type, strlen(type), more.p, more.len, left);
        v->file = fd;
        v->left = v->head_only ? 0 : left;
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
    free(s->list);
    free(s->polls);
    *s = (Site){.net = -1};
}
static void site_close(int64_t i, int line) {
    (void)line;
    if (i >= 0 && i < site_count && sites[i].net >= 0) site_end(&sites[i]);
}
#endif

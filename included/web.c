
// ---------------------------------------------------------------- web
// The program `curl` does the work: Windows and Mac have it, and it knows how to stay safe.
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
static Text *web_run(Text *address, Text *method, Text *headers, Text *data, int line) {
    int shown = (int)(address->len > 200 ? 200 : address->len);
    if (!(address->len > 7 && !memcmp(address->data, "http://", 7)) && !(address->len > 8 && !memcmp(address->data, "https://", 8)))
        fail(line, "\"%.*s\" is not the address of a page (it must start with https://)", shown, address->data);
    int file = data->len > 0 && !data->data[0]; // see web.download
    if (!file && memchr(data->data, 0, (size_t)data->len)) fail(line, "this data has a letter number 0, it can't be sent");
    Show in = {0}, out = {0}, err = {0}, url = {0};
    for (int64_t i = 0; i < address->len; i++) { // spaces and accents
        unsigned char c = (unsigned char)address->data[i];
        char b[4];
        if (c > 32 && c < 127 && c != '"') sh(&url, address->data + i, 1);
        else sh(&url, b, (size_t)snprintf(b, sizeof b, "%%%02X", c));
    }
    SH(&in, "silent\nshow-error\nlocation\ngloboff\nmax-redirs = 10\nconnect-timeout = 20\nspeed-limit = 1\nspeed-time = 60\n"
            "proto = \"=http,https\"\nproto-redir = \"=http,https\"\nuser-agent = \"Colibri\"\nwrite-out = \"\\n%{http_code}\"\n");
    web_quote(&in, "url", url.p, (int64_t)url.len);
    if (file) {
        SH(&in, "fail\n");
        web_quote(&in, "output", data->data + 1, data->len - 1);
    } else if (method->len) {
        web_quote(&in, "request", method->data, method->len);
        if (data->len || !memcmp(method->data, "P", 1)) web_quote(&in, "data-raw", data->data, data->len);
    }
    for (const char *p = headers->data, *end = p + headers->len; p < end;) {
        const char *q = memchr(p, '\n', (size_t)(end - p));
        if (!q) q = end;
        if (q > p && *p != '@') web_quote(&in, "header", p, q - p);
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
        if (answer >= 400) fail(line, "\"%.*s\" answered %d%s", shown, address->data, answer, answer == 404 ? " (this page doesn't exist)" : "");
        if (code == 6 || code == 7) fail(line, "can't reach \"%.*s\": wrong address, or no Internet", shown, address->data);
        fail(line, "can't get \"%.*s\" (%s)", shown, address->data, why);
    }
    Text *r = t_new(out.p, n);
    free(out.p);
    free(err.p);
    return r;
}

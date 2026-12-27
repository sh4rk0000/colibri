
#ifndef __wasm__ // a web page can't open connections
// ---------------------------------------------------------------- net
#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
typedef SOCKET Sock;
#define NO_SOCK INVALID_SOCKET
#define poll WSAPoll
#define sock_close closesocket
#define SOCK_WOULD_WAIT (WSAGetLastError() == WSAEWOULDBLOCK)
#define SOCK_INTERRUPTED 0
#define SOCK_FLAGS 0
#else
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <signal.h>
#include <sys/socket.h>
typedef int Sock;
#define NO_SOCK (-1)
#define sock_close close
#define SOCK_WOULD_WAIT (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINPROGRESS)
#define SOCK_INTERRUPTED (errno == EINTR)
#ifdef MSG_NOSIGNAL
#define SOCK_FLAGS MSG_NOSIGNAL
#else
#define SOCK_FLAGS 0
#endif
#endif

#define LINE_MAX_BYTES ((size_t)64 << 20) // one message can't fill the memory
enum { NET_FREE, NET_CLIENT, NET_SERVER, NET_UDP };
typedef struct {
    int kind, server; // server: the one it came to, -1 when we called
    Sock s;
    char *in; // what arrived and was not read yet: from..len
    size_t from, len, cap, seen; // no end of line before `seen`
    uint8_t ended, told;         // the other side left; and next() said it
    // for a server: what next() found. For udp: the last packet.
    const char *news, *text; // text: in the memory of the client it comes from
    size_t text_len;
    char host[64];
    int port, turn;
} Net;
static Net *nets;
static int net_count;

static int net_add(int kind, Sock s) {
    int i = 0;
    while (i < net_count && nets[i].kind) i++;
    if (i == net_count) {
        int n = net_count ? net_count * 2 : 16;
        nets = realloc(nets, (size_t)n * sizeof *nets);
        if (!nets) out_of_memory();
        memset(nets + net_count, 0, (size_t)(n - net_count) * sizeof *nets);
        net_count = n;
    }
    nets[i] = (Net){.kind = kind, .server = -1, .s = s, .news = "", .text = ""};
    return i;
}
static Net *net_get(int64_t i, int line) {
    if (i < 0 || i >= net_count || !nets[i].kind) fail(line, "this connection was closed");
    return &nets[i];
}
static void net_close(int64_t i, int line) {
    (void)line;
    if (i < 0 || i >= net_count || !nets[i].kind) return;
    sock_close(nets[i].s);
    free(nets[i].in);
    memset(&nets[i], 0, sizeof nets[i]);
}
static void net_start(void) {
    static int done;
    if (done++) return;
#ifdef _WIN32
    WSADATA w;
    WSAStartup(MAKEWORD(2, 2), &w);
#else
    signal(SIGPIPE, SIG_IGN);
#endif
}
static const char *net_why(void) {
#ifdef _WIN32
    static char b[200];
    b[0] = 0;
    FormatMessageA(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, NULL, (DWORD)WSAGetLastError(), MAKELANGID(LANG_ENGLISH, SUBLANG_DEFAULT), b, sizeof b, NULL);
    b[strcspn(b, "\r\n")] = 0;
    return b;
#else
    return strerror(errno);
#endif
}
static void net_setup(Sock s, int tcp) {
    int one = 1;
#ifdef _WIN32
    u_long on = 1;
    ioctlsocket(s, FIONBIO, &on);
#else
    fcntl(s, F_SETFL, fcntl(s, F_GETFL) | O_NONBLOCK);
    fcntl(s, F_SETFD, FD_CLOEXEC);
#ifdef SO_NOSIGPIPE
    setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof one);
#endif
#endif
    if (tcp) setsockopt(s, IPPROTO_TCP, TCP_NODELAY, (void *)&one, sizeof one); // short messages leave at once
}
static void net_address(const struct sockaddr *a, socklen_t n, char *host, int *port) {
    char p[16] = "";
    if (getnameinfo(a, n, host, 64, p, sizeof p, NI_NUMERICHOST | NI_NUMERICSERV)) host[0] = 0;
    if (!strncmp(host, "::ffff:", 7)) memmove(host, host + 7, strlen(host + 7) + 1);
    *port = atoi(p);
}
static struct addrinfo *net_find(Text *host, int64_t port, int type, int family, int flags, int line) {
    net_start();
    if (port < 0 || port > 65535) fail(line, "a port is a number from 1 to 65535, not %lld", (long long)port);
    char h[256], p[16];
    if (host->len >= (int64_t)sizeof h || memchr(host->data, 0, (size_t)host->len)) fail(line, "this name of computer is too long");
    memcpy(h, host->data, (size_t)host->len);
    h[host->len] = 0;
    snprintf(p, sizeof p, "%d", (int)port);
    struct addrinfo want = {.ai_family = family, .ai_socktype = type, .ai_flags = flags}, *found = NULL;
    if (getaddrinfo(h[0] ? h : NULL, p, &want, &found) || !found) return NULL;
    return found;
}

// Waits until something can be done. Seconds below 0: as long as needed. Gives how many are ready.
static int net_wait(struct pollfd *p, int n, double until) {
    out_flush();
    for (;;) {
        int ms = -1;
        if (until >= 0) {
            double left = (until - now_seconds()) * 1000;
            ms = left <= 0 ? 0 : left > 1e6 ? 1000000 : (int)ceil(left);
        }
        int r = poll(p, (unsigned)n, ms);
        if (r > 0) return r;
        if (r < 0 && !SOCK_INTERRUPTED) return 0;
        if (until >= 0 && now_seconds() >= until) return 0;
    }
}
static double net_until(double seconds) { return seconds < 0 ? -1 : now_seconds() + (seconds > 1e9 ? 1e9 : seconds); }

static int64_t net_connect(Text *host, int64_t port, double seconds, int line) {
    struct addrinfo *all = net_find(host, port, SOCK_STREAM, AF_UNSPEC, 0, line), *a;
    int shown = (int)(host->len > 100 ? 100 : host->len);
    if (!all) fail(line, "can't find the computer \"%.*s\"", shown, host->data);
    double until = net_until(seconds);
    for (a = all; a; a = a->ai_next) {
        Sock s = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
        if (s == NO_SOCK) continue;
        net_setup(s, 1);
        int bad = connect(s, a->ai_addr, (socklen_t)a->ai_addrlen);
        if (bad && SOCK_WOULD_WAIT) {
            struct pollfd p = {.fd = s, .events = POLLOUT};
            bad = 1;
            if (net_wait(&p, 1, until)) {
                socklen_t n = sizeof bad;
                getsockopt(s, SOL_SOCKET, SO_ERROR, (void *)&bad, &n);
            }
        }
        if (!bad) {
            freeaddrinfo(all);
            return net_add(NET_CLIENT, s);
        }
        sock_close(s);
    }
    freeaddrinfo(all);
    fail(line, "nobody answers at \"%.*s\", port %d", shown, host->data, (int)port);
}
static Sock net_bind(Text *host, int64_t port, int type, int line) {
    // one door for the old and the new kind of address, if the system has the new one
    struct addrinfo *a = net_find(host, port, type, host->len ? AF_UNSPEC : AF_INET6, AI_PASSIVE, line);
    Sock s = a ? socket(a->ai_family, a->ai_socktype, a->ai_protocol) : NO_SOCK;
    if (s == NO_SOCK && !host->len) {
        if (a) freeaddrinfo(a);
        a = net_find(host, port, type, AF_INET, AI_PASSIVE, line);
        s = a ? socket(a->ai_family, a->ai_socktype, a->ai_protocol) : NO_SOCK;
    }
    if (s == NO_SOCK) fail(line, "can't use the address \"%.*s\"", (int)(host->len > 100 ? 100 : host->len), host->data);
    int one = 1, zero = 0;
    if (a->ai_family == AF_INET6) setsockopt(s, IPPROTO_IPV6, IPV6_V6ONLY, (void *)&zero, sizeof zero);
#ifdef _WIN32
    setsockopt(s, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, (void *)&one, sizeof one);
#else
    if (type == SOCK_STREAM) setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
#endif
    net_setup(s, 0);
    if (bind(s, a->ai_addr, (socklen_t)a->ai_addrlen) || (type == SOCK_STREAM && listen(s, SOMAXCONN))) {
        char why[200];
        snprintf(why, sizeof why, "%s", net_why());
        sock_close(s);
        freeaddrinfo(a);
        fail(line, "can't use the port %d (%s)", (int)port, why);
    }
    freeaddrinfo(a);
    return s;
}
static int64_t net_named(int kind, Sock s) { // and remembers its real port
    int i = net_add(kind, s);
    struct sockaddr_storage a;
    socklen_t n = sizeof a;
    if (!getsockname(s, (struct sockaddr *)&a, &n)) net_address((struct sockaddr *)&a, n, nets[i].host, &nets[i].port);
    return i;
}
static int64_t net_listen(Text *host, int64_t port, int line) { return net_named(NET_SERVER, net_bind(host, port, SOCK_STREAM, line)); }

static uint8_t net_send(int64_t i, Text *t, int line) {
    if (i < 0 || i >= net_count || !nets[i].kind) return 0;
    Net *c = net_get(i, line);
    double until = now_seconds() + 10; // somebody who reads nothing must not stop a server
    for (int64_t at = 0; at < t->len;) {
        int64_t k = t->len - at;
        int64_t n = send(c->s, t->data + at, (size_t)(k > 1 << 20 ? 1 << 20 : k), SOCK_FLAGS);
        if (n > 0) {
            at += n;
            continue;
        }
        if (n < 0 && SOCK_INTERRUPTED) continue;
        struct pollfd p = {.fd = c->s, .events = POLLOUT};
        if (!(n < 0 && SOCK_WOULD_WAIT) || !net_wait(&p, 1, until)) {
            c->ended = 1;
            KEEP(t);
            return 0;
        }
    }
    KEEP(t);
    return 1;
}
static void net_fill(Net *c) { // takes what has arrived
    for (;;) {
        if (c->from && c->from == c->len) c->from = c->len = c->seen = 0;
        if (c->cap - c->len < 65536) {
            if (c->len > c->from) memmove(c->in, c->in + c->from, c->len - c->from);
            c->len -= c->from;
            c->seen -= c->from;
            c->from = 0;
            if (c->cap - c->len < 65536) {
                c->cap = c->cap ? c->cap * 2 : 131072;
                c->in = realloc(c->in, c->cap);
                if (!c->in) out_of_memory();
            }
        }
        int64_t n = recv(c->s, c->in + c->len, 65536, 0);
        if (n > 0) {
            c->len += (size_t)n;
            if (c->len - c->from > LINE_MAX_BYTES) c->ended = 1;
            if (n == 65536 && !c->ended) continue;
            return;
        }
        if (n < 0 && SOCK_INTERRUPTED) continue;
        if (n < 0 && SOCK_WOULD_WAIT) return;
        c->ended = 1;
        return;
    }
}
static const char *net_cut(Net *c, int all, size_t *n) { // the next line, or NULL
    char *end = c->len > c->seen ? memchr(c->in + c->seen, '\n', c->len - c->seen) : NULL;
    if (!end) {
        c->seen = c->len;
        if (!all || c->from == c->len) return NULL;
        end = c->in + c->len; // the last one has no end of line
    }
    size_t a = c->from, b = (size_t)(end - c->in);
    c->from = c->seen = b < c->len ? b + 1 : b;
    if (b > a && c->in[b - 1] == '\r') b--;
    *n = b - a;
    return c->in + a;
}
static Text *net_line(int64_t i, double seconds, int line) {
    Net *c = net_get(i, line);
    double until = net_until(seconds);
    for (;;) {
        size_t n;
        const char *t = net_cut(c, c->ended, &n);
        if (t) return t_new(t, n);
        if (c->ended) return &t_empty;
        struct pollfd p = {.fd = c->s, .events = POLLIN};
        if (!net_wait(&p, 1, until)) return &t_empty;
        net_fill(c);
    }
}
static Text *net_some(int64_t i, double seconds, int line) {
    Net *c = net_get(i, line);
    double until = net_until(seconds);
    while (c->from == c->len && !c->ended) {
        struct pollfd p = {.fd = c->s, .events = POLLIN};
        if (!net_wait(&p, 1, until)) return &t_empty;
        net_fill(c);
    }
    Text *t = t_new(c->in + c->from, c->len - c->from);
    c->from = c->len = c->seen = 0;
    return t;
}
static uint8_t net_open(int64_t i, int line) { // is there still something to read?
    (void)line;
    return i >= 0 && i < net_count && nets[i].kind && !(nets[i].ended && nets[i].from == nets[i].len);
}

// The next news of a server: who it is about, or -1. The clients take turns.
static int64_t net_next(int64_t i, double seconds, int line) {
    double until = net_until(seconds);
    struct pollfd *p = NULL;
    for (;;) {
        Net *s = net_get(i, line);
        s->text_len = 0;
        for (int k = 1; k <= net_count; k++) {
            int j = (s->turn + k) % net_count;
            Net *c = &nets[j];
            if (c->kind != NET_CLIENT || c->server != i || c->told) continue;
            size_t length;
            const char *t = net_cut(c, c->ended, &length);
            if (!t && !c->ended) continue;
            s->turn = j;
            s->news = t ? "message" : "left";
            if (t) s->text = t, s->text_len = length;
            else c->told = 1;
            free(p);
            return j;
        }
        p = realloc(p, (size_t)(net_count + 1) * sizeof *p);
        if (!p) out_of_memory();
        int n = 1;
        p[0] = (struct pollfd){.fd = s->s, .events = POLLIN};
        for (int j = 0; j < net_count; j++)
            if (nets[j].kind == NET_CLIENT && nets[j].server == i && !nets[j].ended) p[n++] = (struct pollfd){.fd = nets[j].s, .events = POLLIN};
        if (!net_wait(p, n, until)) {
            free(p);
            s->news = "";
            return -1;
        }
        for (int j = 0, k = 1; j < net_count && k < n; j++)
            if (nets[j].kind == NET_CLIENT && nets[j].server == i && !nets[j].ended && p[k++].revents) net_fill(&nets[j]);
        if (p[0].revents) {
            struct sockaddr_storage a;
            socklen_t z = sizeof a;
            Sock c = accept(s->s, (struct sockaddr *)&a, &z);
            if (c == NO_SOCK) {
                if (!SOCK_WOULD_WAIT && !SOCK_INTERRUPTED) wait_seconds(0.05); // too many clients: let some leave
                continue;
            }
            net_setup(c, 1);
            int j = net_add(NET_CLIENT, c);
            nets[j].server = (int)i;
            net_address((struct sockaddr *)&a, z, nets[j].host, &nets[j].port);
            nets[i].news = "joined";
            free(p);
            return j;
        }
    }
}
static Text *net_news(int64_t i, int line) { return t_new(net_get(i, line)->news, strlen(net_get(i, line)->news)); }
static Text *net_text(int64_t i, int line) { return t_new(net_get(i, line)->text, net_get(i, line)->text_len); }
static Text *net_host(int64_t i, int line) { return t_new(net_get(i, line)->host, strlen(net_get(i, line)->host)); }
static int64_t net_port(int64_t i, int line) { return net_get(i, line)->port; }

static int64_t udp_open(Text *host, int64_t port, int line) { return net_named(NET_UDP, net_bind(host, port, SOCK_DGRAM, line)); }
static void udp_send(int64_t i, Text *host, int64_t port, Text *t, int line) {
    Net *u = net_get(i, line);
    if (t->len > 65507) fail(line, "a packet can hold 65507 bytes, this one has %lld", (long long)t->len);
    struct sockaddr_storage me;
    socklen_t n = sizeof me;
    int six = !getsockname(u->s, (struct sockaddr *)&me, &n) && me.ss_family == AF_INET6;
    // through a door of the new kind, old addresses are written ::ffff:1.2.3.4
#ifndef AI_V4MAPPED
#define AI_V4MAPPED 0x800
#endif
    struct addrinfo *a = net_find(host, port, SOCK_DGRAM, six ? AF_INET6 : AF_INET, six ? AI_V4MAPPED : 0, line);
    if (!a) fail(line, "can't find the computer \"%.*s\"", (int)(host->len > 100 ? 100 : host->len), host->data);
    sendto(u->s, t->data, (size_t)t->len, SOCK_FLAGS, a->ai_addr, (socklen_t)a->ai_addrlen); // may get lost: that is udp
    freeaddrinfo(a);
    KEEP(t);
}
static Text *udp_read(int64_t i, double seconds, int line) {
    static char b[65536];
    Net *u = net_get(i, line);
    double until = net_until(seconds);
    for (;;) {
        struct sockaddr_storage a;
        socklen_t z = sizeof a;
        int64_t n = recvfrom(u->s, b, sizeof b, 0, (struct sockaddr *)&a, &z);
        if (n >= 0) {
            net_address((struct sockaddr *)&a, z, u->host, &u->port);
            return t_new(b, (size_t)n);
        }
        struct pollfd p = {.fd = u->s, .events = POLLIN};
        if (!SOCK_WOULD_WAIT && !SOCK_INTERRUPTED) wait_seconds(0.001); // Windows tells here that a past packet was refused
        if (!net_wait(&p, 1, until)) {
            u->host[0] = 0;
            u->port = 0;
            return &t_empty;
        }
    }
}
#endif

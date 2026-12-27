
// Everything that talks to the system: the window, the keyboard, the gamepads, the clipboard and
// the sound card. One part for each system, with the functions declared at the start of game.c.

#ifdef _WIN32
// ---------------------------------------------------------------- game: Windows
#include <mmsystem.h>

static HWND win;
static int win_key(WPARAM k) {
    if ((k >= 'A' && k <= 'Z') || (k >= '0' && k <= '9')) return key_of_letter((uint32_t)k);
    if (k >= VK_NUMPAD0 && k <= VK_NUMPAD9) return (int)(k - VK_NUMPAD0) + 26;
    switch (k) {
    case VK_LEFT: return KEY_LEFT;
    case VK_RIGHT: return KEY_RIGHT;
    case VK_UP: return KEY_UP;
    case VK_DOWN: return KEY_DOWN;
    case VK_SPACE: return KEY_SPACE;
    case VK_RETURN: return KEY_ENTER;
    case VK_ESCAPE: return KEY_ESCAPE;
    case VK_TAB: return KEY_TAB;
    case VK_BACK: return KEY_BACKSPACE;
    case VK_DELETE: return KEY_DELETE;
    case VK_HOME: return KEY_HOME;
    case VK_END: return KEY_END;
    case VK_PRIOR: return KEY_PAGEUP;
    case VK_NEXT: return KEY_PAGEDOWN;
    case VK_SHIFT: return KEY_SHIFT;
    case VK_CONTROL: return KEY_CTRL;
    }
    return -1;
}
static void win_text(uint32_t c) { // half a letter at a time for the emojis
    static uint32_t first;
    if (c >= 0xD800 && c < 0xDC00) {
        first = c;
        return;
    }
    wchar_t w[3] = {(wchar_t)(c >= 0xDC00 && c < 0xE000 ? first : c), (wchar_t)(c >= 0xDC00 && c < 0xE000 ? c : 0), 0};
    char b[16] = "";
    if (w[0]) WideCharToMultiByte(CP_UTF8, 0, w, -1, b, sizeof b, NULL, NULL);
    game_event_text(b);
}
static void win_button(int which, int down, LPARAM at) {
    game_event_mouse((short)LOWORD(at), (short)HIWORD(at));
    if (down) SetCapture(win); // to know where the mouse goes, even out of the window
    game_event_button(which, down);
    if (!game.button[0] && !game.button[1] && !game.button[2]) ReleaseCapture();
}
static void win_paint(HDC dc) {
    BITMAPINFO b = {.bmiHeader = {.biSize = sizeof(BITMAPINFOHEADER), .biWidth = game.pw, .biHeight = -game.ph, .biPlanes = 1, .biBitCount = 32}};
    SetDIBitsToDevice(dc, game.px_x, game.px_y, (DWORD)game.pw, (DWORD)game.ph, 0, 0, 0, (UINT)game.ph, game.px, &b, DIB_RGB_COLORS);
}
static LRESULT CALLBACK win_event(HWND w, UINT m, WPARAM a, LPARAM b) {
    switch (m) {
    case WM_CLOSE: game.closed = 1; return 0;
    case WM_KEYDOWN: case WM_SYSKEYDOWN:
        game.shortcut = GetKeyState(VK_CONTROL) < 0 && GetKeyState(VK_MENU) >= 0; // both together are AltGr, that makes letters
        game_event_key(win_key(a), 1);
        if (m == WM_KEYDOWN) return 0;
        break;
    case WM_KEYUP: case WM_SYSKEYUP:
        game_event_key(win_key(a), 0);
        if (m == WM_KEYUP) return 0;
        break;
    case WM_CHAR: win_text((uint32_t)a); return 0;
    case WM_SYSCOMMAND:
        if ((a & 0xFFF0) == SC_KEYMENU && b != ' ') return 0; // the Alt key alone would stop the program until another key
        break;
    case WM_KILLFOCUS: game_event_away(); break;
    case WM_SIZE:
        game_event_size(LOWORD(b), HIWORD(b));
        InvalidateRect(w, NULL, TRUE);
        break;
    case WM_MOUSEMOVE: game_event_mouse((short)LOWORD(b), (short)HIWORD(b)); return 0;
    case WM_LBUTTONDOWN: win_button(0, 1, b); return 0;
    case WM_LBUTTONUP: win_button(0, 0, b); return 0;
    case WM_RBUTTONDOWN: win_button(1, 1, b); return 0;
    case WM_RBUTTONUP: win_button(1, 0, b); return 0;
    case WM_MBUTTONDOWN: win_button(2, 1, b); return 0;
    case WM_MBUTTONUP: win_button(2, 0, b); return 0;
    case WM_MOUSEWHEEL: game_event_wheel(-(short)HIWORD(a) / 120.0); return 0;
    case WM_PAINT: {
        PAINTSTRUCT p;
        HDC dc = BeginPaint(w, &p);
        if (game.px && !card_shown()) win_paint(dc);
        EndPaint(w, &p);
        return 0;
    }
    }
    return DefWindowProcW(w, m, a, b);
}
static void win_message(const char *text) {
    wchar_t w[2200] = {0};
    MultiByteToWideChar(CP_UTF8, 0, text, -1, w, 2199);
    MessageBoxW(NULL, w, L"Colibri", MB_ICONERROR);
}
static void sys_open(const char *title, int line) {
    DWORD list[2];
    if (GetConsoleProcessList(list, 2) == 1) { // started with a double click: only the game must be seen
        FreeConsole();
        out_tty = 0;
        show_error = win_message;
    }
    SetProcessDPIAware();
    timeBeginPeriod(1); // short waits
    WNDCLASSEXW c = {.cbSize = sizeof c, .lpfnWndProc = win_event, .hInstance = GetModuleHandleW(NULL), .hCursor = LoadCursorW(NULL, (LPCWSTR)IDC_ARROW),
                     .hIcon = LoadIconW(NULL, (LPCWSTR)IDI_APPLICATION), .hbrBackground = GetStockObject(game.follow ? WHITE_BRUSH : BLACK_BRUSH), .lpszClassName = L"Colibri"};
    RegisterClassExW(&c);
    DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | (game.follow ? WS_THICKFRAME | WS_MAXIMIZEBOX : 0);
    HDC dc = GetDC(NULL);
    game.base = GetDeviceCaps(dc, LOGPIXELSX) / 96.0; // 1.5 when the user chose to see everything at 150 %
    ReleaseDC(NULL, dc);
    RECT all = {0, 0, 1024, 768}, r = {0};
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &all, 0);
    AdjustWindowRectEx(&r, style, FALSE, 0);
    double room_w = all.right - all.left - (r.right - r.left), room_h = all.bottom - all.top - (r.bottom - r.top), w = game.w * game.base, h = game.h * game.base;
    double less = fmin(1, fmin(room_w / w, room_h / h)); // the whole window must be seen
    r = (RECT){0, 0, (LONG)fmax(1, game.follow ? fmin(w, room_w) : w * less), (LONG)fmax(1, game.follow ? fmin(h, room_h) : h * less)};
    game_event_size(r.right, r.bottom);
    AdjustWindowRectEx(&r, style, FALSE, 0);
    int out_w = r.right - r.left, out_h = r.bottom - r.top;
    wchar_t t[300] = L"";
    MultiByteToWideChar(CP_UTF8, 0, title, -1, t, 299);
    win = CreateWindowExW(0, L"Colibri", t, style, all.left + (all.right - all.left - out_w) / 2, all.top + (all.bottom - all.top - out_h) / 2, out_w, out_h, NULL, NULL, c.hInstance, NULL);
    if (!win) fail(line, "can't open a window");
    if (watched.again) {
        int *p = watched.place, sized = p[2] > 0;
        SetWindowPos(win, NULL, p[0], p[1], p[2], p[3], SWP_NOZORDER | SWP_NOACTIVATE | (sized ? 0 : SWP_NOSIZE));
        ShowWindow(win, SW_SHOWNOACTIVATE);
        return;
    }
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
}
static int sys_place(int *place) {
    RECT r;
    if (IsIconic(win) || !GetWindowRect(win, &r)) return 0;
    place[0] = r.left, place[1] = r.top, place[2] = r.right - r.left, place[3] = r.bottom - r.top;
    return 1;
}
static void sys_events(void) {
    MSG m;
    while (PeekMessageW(&m, NULL, 0, 0, PM_REMOVE)) {
        TranslateMessage(&m); // keys become letters
        DispatchMessageW(&m);
    }
}
static void sys_wait(double most) { MsgWaitForMultipleObjectsEx(0, NULL, (DWORD)(most * 1000), QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
static void sys_show(void) {
    HDC dc = GetDC(win);
    win_paint(dc);
    ReleaseDC(win, dc);
}
static void sys_close(void) { DestroyWindow(win); }
static void sys_full_screen(int on) {
    static LONG_PTR style; // before, 0: not in full screen
    static RECT place;
    if (on == (style != 0)) return;
    if (on) {
        MONITORINFO m = {.cbSize = sizeof m};
        if (!GetMonitorInfoW(MonitorFromWindow(win, MONITOR_DEFAULTTONEAREST), &m)) return;
        style = GetWindowLongPtrW(win, GWL_STYLE);
        GetWindowRect(win, &place);
        SetWindowLongPtrW(win, GWL_STYLE, WS_POPUP | WS_VISIBLE);
        SetWindowPos(win, HWND_TOP, m.rcMonitor.left, m.rcMonitor.top, m.rcMonitor.right - m.rcMonitor.left, m.rcMonitor.bottom - m.rcMonitor.top, SWP_FRAMECHANGED);
    } else {
        SetWindowLongPtrW(win, GWL_STYLE, style);
        SetWindowPos(win, HWND_TOP, place.left, place.top, place.right - place.left, place.bottom - place.top, SWP_FRAMECHANGED);
        style = 0;
    }
}

static void sys_copy(const char *text, size_t n) {
    int size = MultiByteToWideChar(CP_UTF8, 0, text, (int)n, NULL, 0);
    HGLOBAL h = GlobalAlloc(GMEM_MOVEABLE, ((size_t)size + 1) * 2);
    wchar_t *w = h ? GlobalLock(h) : NULL;
    if (!w) return;
    MultiByteToWideChar(CP_UTF8, 0, text, (int)n, w, size);
    w[size] = 0;
    GlobalUnlock(h);
    if (!OpenClipboard(win)) {
        GlobalFree(h);
        return;
    }
    EmptyClipboard();
    if (!SetClipboardData(CF_UNICODETEXT, h)) GlobalFree(h);
    CloseClipboard();
}
static char *sys_paste(size_t *n) {
    if (!OpenClipboard(win)) return NULL;
    char *b = NULL;
    HANDLE h = GetClipboardData(CF_UNICODETEXT);
    const wchar_t *w = h ? GlobalLock(h) : NULL;
    if (w) {
        int size = WideCharToMultiByte(CP_UTF8, 0, w, -1, NULL, 0, NULL, NULL);
        if (size > 0 && (b = malloc((size_t)size))) {
            WideCharToMultiByte(CP_UTF8, 0, w, -1, b, size, NULL, NULL);
            *n = (size_t)size - 1;
        }
        GlobalUnlock(h);
    }
    CloseClipboard();
    return b;
}

static struct {
    void (*what)(size_t band);
    LONG next;
} share;
static void CALLBACK win_share(PTP_CALLBACK_INSTANCE i, void *arg, PTP_WORK w) {
    (void)i, (void)arg, (void)w;
    SPEED_HELP();
    share.what((size_t)InterlockedIncrement(&share.next) - 1);
}
static void sys_share(void (*what)(size_t band), size_t n) {
    static PTP_WORK work;
    SPEED_GIVE();
    if (!work) work = CreateThreadpoolWork(win_share, NULL, NULL);
    if (!work) {
        for (size_t i = 0; i < n; i++) what(i);
        return;
    }
    share.what = what, share.next = 0;
    for (size_t i = 0; i < n; i++) SubmitThreadpoolWork(work);
    WaitForThreadpoolWorkCallbacks(work, FALSE);
}

static void sys_pads(void) {
    typedef struct { // XINPUT_STATE
        DWORD turn;
        WORD buttons;
        BYTE left, right;
        SHORT x, y, x2, y2;
    } State;
    static DWORD(WINAPI * get)(DWORD, State *);
    static int tried, turn;
    if (!tried) {
        tried = 1;
        static const char *const files[] = {"xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"};
        for (int i = 0; i < 3 && !get; i++) {
            HMODULE m = LoadLibraryA(files[i]);
            if (m) get = (void *)GetProcAddress(m, "XInputGetState");
        }
    }
    if (!get) return;
    turn++;
    for (int i = 0; i < PADS; i++) {
        Pad *p = &game.raw[i];
        if (!p->here && turn > PADS && turn % 128 != i * 32) continue; // it is slow to ask for a gamepad that is not there
        State s = {0};
        p->here = !get((DWORD)i, &s);
        if (!p->here) continue;
        static const WORD bits[PAD_BUTTONS] = {0x1000, 0x2000, 0x4000, 0x8000, 0x100, 0x200, 0, 0, 0x40, 0x80, 0x20, 0x10, 4, 8, 1, 2};
        p->down = 0;
        for (int k = 0; k < PAD_BUTTONS; k++)
            if (s.buttons & bits[k]) p->down |= 1u << k;
        if (s.left > 60) p->down |= 1u << 6;
        if (s.right > 60) p->down |= 1u << 7;
        p->stick[0] = s.x / 32767.0, p->stick[1] = -s.y / 32767.0, p->stick[2] = s.x2 / 32767.0, p->stick[3] = -s.y2 / 32767.0;
    }
}

static SRWLOCK sound_door = SRWLOCK_INIT;
static void sys_sound_lock(int on) {
    if (on) AcquireSRWLockExclusive(&sound_door);
    else ReleaseSRWLockExclusive(&sound_door);
}
static HWAVEOUT win_out;
static HANDLE win_need; // Windows finished one of the pieces
static DWORD WINAPI win_sound(void *arg) {
    enum { PIECES = 5, PIECE = 441 }; // 10 thousandths of a second each
    static int16_t data[PIECES][PIECE * 2];
    static WAVEHDR head[PIECES];
    (void)arg;
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    for (int i = 0; i < PIECES; i++) {
        head[i].lpData = (char *)data[i];
        head[i].dwBufferLength = sizeof data[i];
        if (waveOutPrepareHeader(win_out, &head[i], sizeof head[i])) return 0;
        head[i].dwFlags |= WHDR_DONE;
    }
    for (int i = 0;; i = (i + 1) % PIECES) {
        while (!(*(volatile DWORD *)&head[i].dwFlags & WHDR_DONE)) WaitForSingleObject(win_need, 100);
        sound_mix16(data[i], PIECE);
        head[i].dwFlags &= ~(DWORD)WHDR_DONE;
        if (waveOutWrite(win_out, &head[i], sizeof head[i])) return 0; // the sound card is gone
    }
}
static int sys_sound_start(void) {
    WAVEFORMATEX f = {WAVE_FORMAT_PCM, 2, SOUND_RATE, SOUND_RATE * 4, 4, 16, 0};
    win_need = CreateEventW(NULL, FALSE, FALSE, NULL);
    if (!win_need || waveOutOpen(&win_out, WAVE_MAPPER, &f, (DWORD_PTR)win_need, 0, CALLBACK_EVENT)) return 0;
    HANDLE t = CreateThread(NULL, 0, win_sound, NULL, 0, NULL);
    if (t) CloseHandle(t);
    return t != NULL;
}

#elif !defined __wasm__
// ---------------------------------------------------------------- game: Mac and Linux
#include <pthread.h>
static pthread_mutex_t sound_door = PTHREAD_MUTEX_INITIALIZER;
static void sys_sound_lock(int on) {
    if (on) pthread_mutex_lock(&sound_door);
    else pthread_mutex_unlock(&sound_door);
}
#endif

#ifdef __APPLE__
// ---------------------------------------------------------------- game: Mac
// The system is asked by name while the program runs, so any computer can make the Mac program.
#include <dlfcn.h>

typedef void *Id;
typedef struct {
    double x, y;
} MacPoint;
typedef struct {
    double x, y, w, h;
} MacRect;
static Id (*mac_class)(const char *), (*mac_sel)(const char *);
static void *mac_send, *mac_send_rect; // the second one is for a function that gives a MacRect
static void *(*mac_space)(void), *(*mac_provider)(void *, const void *, size_t, void *), *(*mac_picture)(size_t, size_t, size_t, size_t, size_t, void *, uint32_t, void *, const double *, bool, int);
static void (*mac_free_picture)(void *), (*mac_free_provider)(void *);
static void *(*mac_push)(void);
static void (*mac_pop)(void *);
static Id mac_app, mac_window, mac_view, mac_layer, mac_colors, mac_mode, mac_typist;
static double mac_dots, mac_high; // real points for one point of the Mac, and the height of the window
static unsigned long mac_style;
#define CLASS(name) mac_class(name)
#define SEND(ret, to, name, types, ...) ((ret(*) types)mac_send)(to, mac_sel(name), ##__VA_ARGS__)
#define SEND0(ret, to, name) SEND(ret, to, name, (Id, Id))
#define SEND1(ret, to, name, T, v) SEND(ret, to, name, (Id, Id, T), v)

static MacRect mac_rect(Id to, const char *name) { return ((MacRect(*)(Id, Id))mac_send_rect)(to, mac_sel(name)); }
static Id mac_text(const char *s) { return SEND1(Id, CLASS("NSString"), "stringWithUTF8String:", const char *, s); }
static void mac_size(void) {
    MacRect r = mac_rect(mac_view, "frame");
    mac_dots = SEND0(double, mac_window, "backingScaleFactor");
    if (!(mac_dots >= 1)) mac_dots = 1;
    mac_high = r.h;
    game.base = mac_dots;
    game_event_size((int)(r.w * mac_dots), (int)(r.h * mac_dots));
}
#define FOUND(to, lib, name) ((*(void **)&to = dlsym(lib, name)) != NULL)
static int mac_start(void) { // the language of the system
    void *objc = dlopen("/usr/lib/libobjc.A.dylib", RTLD_LAZY);
    if (!objc || !FOUND(mac_class, objc, "objc_getClass") || !FOUND(mac_sel, objc, "sel_registerName") || !FOUND(mac_send, objc, "objc_msgSend")) return 0;
    mac_send_rect = mac_send;
#ifdef __x86_64__
    if (!FOUND(mac_send_rect, objc, "objc_msgSend_stret")) return 0;
#endif
    return FOUND(mac_push, objc, "objc_autoreleasePoolPush") && FOUND(mac_pop, objc, "objc_autoreleasePoolPop");
}
static void sys_open(const char *title, int line) {
    void *kit = dlopen("/System/Library/Frameworks/AppKit.framework/AppKit", RTLD_LAZY), *cg = dlopen("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics", RTLD_LAZY);
    if (!mac_start() || !kit || !cg) fail(line, "can't open a window");
#define FIND(to, lib, name) if (!FOUND(to, lib, name)) fail(line, "can't open a window (%s)", name)
    FIND(mac_space, cg, "CGColorSpaceCreateDeviceRGB");
    FIND(mac_provider, cg, "CGDataProviderCreateWithData");
    FIND(mac_picture, cg, "CGImageCreate");
    FIND(mac_free_picture, cg, "CGImageRelease");
    FIND(mac_free_provider, cg, "CGDataProviderRelease");
    void *pool = mac_push();
    mac_app = SEND0(Id, CLASS("NSApplication"), "sharedApplication");
    SEND1(bool, mac_app, "setActivationPolicy:", long, 0);
    MacRect r = {0, 0, game.w, game.h};
    mac_style = game.follow ? 15 : 7; // a title, and buttons to close, to hide and maybe to resize
    mac_window = SEND(Id, SEND0(Id, CLASS("NSWindow"), "alloc"), "initWithContentRect:styleMask:backing:defer:", (Id, Id, MacRect, unsigned long, unsigned long, bool), r, mac_style, 2ul, false);
    if (!mac_window) fail(line, "can't open a window");
    SEND1(void, mac_window, "setReleasedWhenClosed:", bool, false);
    SEND1(void, mac_window, "setTitle:", Id, mac_text(title));
    SEND1(void, mac_window, "setAcceptsMouseMovedEvents:", bool, true);
    SEND0(void, mac_window, "center");
    mac_view = SEND0(Id, mac_window, "contentView");
    SEND1(void, mac_view, "setWantsLayer:", bool, true);
    mac_layer = SEND0(Id, mac_view, "layer");
    if (!game.follow) { // in full screen: the drawing keeps its shape, on black
        SEND1(void, mac_layer, "setContentsGravity:", Id, mac_text("resizeAspect"));
        SEND1(void, mac_window, "setBackgroundColor:", Id, SEND0(Id, CLASS("NSColor"), "blackColor"));
    }
    mac_colors = mac_space();
    mac_mode = SEND0(Id, mac_text("kCFRunLoopDefaultMode"), "retain");
    SEND0(void, mac_app, "finishLaunching");
    if (watched.again) {
        int *p = watched.place;
        r = mac_rect(mac_window, "frame"); // a Mac counts from the bottom: the top left corner is what stays
        if (p[2]) r.w = p[2], r.h = p[3];
        r.x = p[0];
        r.y = p[1] - r.h;
        SEND(void, mac_window, "setFrame:display:", (Id, Id, MacRect, bool), r, true);
        SEND0(void, mac_window, "orderFrontRegardless");
    } else {
        SEND1(void, mac_window, "makeKeyAndOrderFront:", Id, NULL);
        SEND1(void, mac_app, "activateIgnoringOtherApps:", bool, true);
    }
    mac_size();
    mac_pop(pool);
}
static int mac_key(int code, Id event) {
    switch (code) {
    case 123: return KEY_LEFT;
    case 124: return KEY_RIGHT;
    case 126: return KEY_UP;
    case 125: return KEY_DOWN;
    case 49: return KEY_SPACE;
    case 36: case 76: return KEY_ENTER;
    case 53: return KEY_ESCAPE;
    case 48: return KEY_TAB;
    case 51: return KEY_BACKSPACE;
    case 117: return KEY_DELETE;
    case 115: return KEY_HOME;
    case 119: return KEY_END;
    case 116: return KEY_PAGEUP;
    case 121: return KEY_PAGEDOWN;
    }
    // the letter written on the key, whatever the keyboard; the top row gives digits on every keyboard
    static const int digits[] = {29, 18, 19, 20, 21, 23, 22, 26, 28, 25};
    for (int i = 0; i < 10; i++)
        if (code == digits[i]) return 26 + i;
    Id t = SEND0(Id, event, "charactersIgnoringModifiers");
    const char *s = t ? SEND0(const char *, t, "UTF8String") : NULL;
    return s && s[0] && !s[1] ? key_of_letter((uint32_t)s[0]) : -1;
}
// An invisible text view turns the keys into letters: it knows the accents that wait for the next key.
static void mac_type(Id event) {
    if (!mac_typist) {
        Id later = SEND0(Id, CLASS("NSUserDefaults"), "standardUserDefaults"), no = SEND1(Id, CLASS("NSNumber"), "numberWithBool:", bool, false);
        // a key that stays down repeats, instead of showing a list of accents (only for this program)
        SEND1(void, later, "registerDefaults:", Id, SEND(Id, CLASS("NSDictionary"), "dictionaryWithObject:forKey:", (Id, Id, Id, Id), no, mac_text("ApplePressAndHoldEnabled")));
        mac_typist = SEND1(Id, SEND0(Id, CLASS("NSTextView"), "alloc"), "initWithFrame:", MacRect, ((MacRect){-50, -50, 10, 10}));
        static const char *const helpers[] = {"setAutomaticQuoteSubstitutionEnabled:", "setAutomaticDashSubstitutionEnabled:", "setAutomaticTextReplacementEnabled:",
                                              "setAutomaticSpellingCorrectionEnabled:", "setAutomaticTextCompletionEnabled:", "setRichText:"};
        for (size_t i = 0; i < sizeof helpers / sizeof *helpers; i++)
            if (SEND1(bool, mac_typist, "respondsToSelector:", Id, mac_sel(helpers[i]))) SEND1(void, mac_typist, helpers[i], bool, false);
        SEND1(void, mac_view, "addSubview:", Id, mac_typist);
    }
    if (SEND0(Id, mac_window, "firstResponder") != mac_typist) SEND1(bool, mac_window, "makeFirstResponder:", Id, mac_typist);
    SEND1(void, mac_typist, "interpretKeyEvents:", Id, SEND1(Id, CLASS("NSArray"), "arrayWithObject:", Id, event));
    if (SEND0(bool, mac_typist, "hasMarkedText")) return; // an accent waits for its letter
    const char *s = SEND0(const char *, SEND0(Id, mac_typist, "string"), "UTF8String");
    if (!s || !*s) return;
    game_event_text(s);
    SEND1(void, mac_typist, "setString:", Id, mac_text(""));
}
static void sys_events(void) {
    static int held[128]; // the letter may change while a key is down (shift...): remember it
    static int right;     // the button is the right one, because ctrl was down
    void *pool = mac_push();
    Id e;
    while ((e = SEND(Id, mac_app, "nextEventMatchingMask:untilDate:inMode:dequeue:", (Id, Id, unsigned long long, Id, Id, bool), ~0ull, (Id)NULL, mac_mode, true))) {
        long kind = SEND0(long, e, "type");
        if (kind == 10 || kind == 11) {
            int code = SEND0(unsigned short, e, "keyCode") & 127;
            unsigned long with = SEND0(unsigned long, e, "modifierFlags");
            if (kind == 10) {
                int k = mac_key(code, e), command = (with >> 20) & 1;
                if (command && (k == 'q' - 'a' || k == 'w' - 'a')) {
                    game.closed = 1;
                    continue;
                }
                game.shortcut = command || ((with >> 19) & 1 && k >= KEY_LEFT && k <= KEY_DOWN); // the option key also jumps over words
                game_event_key(k, 1);
                if (command) game_event_key(k, 0); // the Mac doesn't say when it goes up
                else {
                    held[code] = k + 1;
                    if (game.typing && !((with >> 18) & 1) && (k < KEY_LEFT || k == KEY_SPACE || (mac_typist && SEND0(bool, mac_typist, "hasMarkedText")))) mac_type(e);
                }
            } else {
                game_event_key(held[code] - 1, 0);
                held[code] = 0;
            }
            continue; // else the Mac makes a noise for each key
        }
        if (kind == 12) {
            unsigned long with = SEND0(unsigned long, e, "modifierFlags");
            game_event_key(KEY_SHIFT, (with >> 17) & 1);
            game_event_key(KEY_CTRL, (with >> 18) & 1);
        }
        if (((kind >= 1 && kind <= 7) || (kind >= 25 && kind <= 27) || kind == 22) && SEND0(Id, e, "window") == mac_window) {
            MacPoint p = SEND0(MacPoint, e, "locationInWindow");
            double x = p.x * mac_dots, y = (mac_high - p.y) * mac_dots;
            int inside = x >= 0 && y >= 0 && x < game.win_w && y < game.win_h; // else it is on the title
            game_event_mouse(x, y);
            if (kind == 1 && inside) game_event_button(right = (SEND0(unsigned long, e, "modifierFlags") >> 18) & 1, 1);
            if (kind == 2) game_event_button(right, 0), right = 0;
            if (kind == 3 && inside) game_event_button(1, 1);
            if (kind == 4) game_event_button(1, 0);
            if (kind == 25 && inside) game_event_button(2, 1);
            if (kind == 26) game_event_button(2, 0);
            if (kind == 22) { // a touchpad counts in points, a wheel in lines
                double by = SEND0(double, e, "scrollingDeltaY");
                game_event_wheel(-by / (SEND0(bool, e, "hasPreciseScrollingDeltas") ? 40 : 1));
            }
        }
        SEND1(void, mac_app, "sendEvent:", Id, e);
    }
    mac_size();
    if (!SEND0(bool, mac_window, "isKeyWindow")) game_event_away();
    if (!SEND0(bool, mac_window, "isVisible") && !SEND0(bool, mac_window, "isMiniaturized") && !SEND0(bool, mac_app, "isHidden")) game.closed = 1;
    mac_pop(pool);
}
static void sys_wait(double most) {
    void *pool = mac_push();
    Id until = SEND1(Id, CLASS("NSDate"), "dateWithTimeIntervalSinceNow:", double, most);
    SEND(Id, mac_app, "nextEventMatchingMask:untilDate:inMode:dequeue:", (Id, Id, unsigned long long, Id, Id, bool), ~0ull, until, mac_mode, false);
    mac_pop(pool);
}
static void mac_release(void *info, const void *p, size_t n) {
    (void)info, (void)n;
    free((void *)p);
}
static void sys_show(void) {
    size_t n = (size_t)game.pw * (size_t)game.ph * 4;
    void *copy = malloc(n), *pool = mac_push();
    if (!copy) out_of_memory();
    memcpy(copy, game.px, n);
    void *from = mac_provider(NULL, copy, n, (void *)mac_release);
    void *picture = mac_picture((size_t)game.pw, (size_t)game.ph, 8, 32, (size_t)game.pw * 4, mac_colors, 2u << 12 | 6u, from, NULL, false, 0); // blue first, last byte not used
    Id t = CLASS("CATransaction");
    SEND0(void, t, "begin");
    SEND1(void, t, "setDisableActions:", bool, true);
    SEND1(void, mac_layer, "setContents:", Id, picture);
    SEND0(void, t, "commit");
    mac_free_picture(picture);
    mac_free_provider(from);
    mac_pop(pool);
}
static int sys_place(int *place) {
    if (SEND0(bool, mac_window, "isMiniaturized")) return 0;
    MacRect r = mac_rect(mac_window, "frame");
    place[0] = (int)r.x, place[1] = (int)(r.y + r.h), place[2] = (int)r.w, place[3] = (int)r.h;
    return 1;
}
static void sys_close(void) { SEND0(void, mac_window, "close"); }
extern void dispatch_apply_f(size_t n, void *queue, void *arg, void (*what)(void *arg, size_t i));
static void mac_share(void *what, size_t i) {
    SPEED_HELP();
    ((void (*)(size_t))what)(i);
}
static void sys_share(void (*what)(size_t band), size_t n) {
    SPEED_GIVE();
    dispatch_apply_f(n, NULL, (void *)what, mac_share);
}
static void sys_full_screen(int on) {
    static int is_on;
    static MacRect place;
    if (on == is_on) return;
    is_on = on;
    void *pool = mac_push();
    if (on) place = mac_rect(mac_window, "frame");
    MacRect to = on ? mac_rect(SEND0(Id, mac_window, "screen"), "frame") : place;
    SEND1(void, mac_app, "setPresentationOptions:", unsigned long, on ? 2 | 8 : 0); // without the Dock and the menus
    SEND1(void, mac_window, "setStyleMask:", unsigned long, on ? 8 : mac_style);     // 8: no title, but it still gets the keys
    SEND(void, mac_window, "setFrame:display:", (Id, Id, MacRect, bool), to, true);
    SEND1(void, mac_window, "makeKeyAndOrderFront:", Id, NULL);
    mac_size();
    mac_pop(pool);
}

static void sys_copy(const char *text, size_t n) {
    void *pool = mac_push();
    Id board = SEND0(Id, CLASS("NSPasteboard"), "generalPasteboard");
    Id t = SEND(Id, SEND0(Id, CLASS("NSString"), "alloc"), "initWithBytes:length:encoding:", (Id, Id, const void *, unsigned long, unsigned long), text, (unsigned long)n, 4ul);
    if (t) {
        SEND0(long, board, "clearContents");
        SEND(bool, board, "setString:forType:", (Id, Id, Id, Id), t, mac_text("public.utf8-plain-text"));
        SEND0(void, t, "release");
    }
    mac_pop(pool);
}
static char *sys_paste(size_t *n) {
    void *pool = mac_push();
    Id t = SEND1(Id, SEND0(Id, CLASS("NSPasteboard"), "generalPasteboard"), "stringForType:", Id, mac_text("public.utf8-plain-text"));
    const char *s = t ? SEND0(const char *, t, "UTF8String") : NULL;
    char *b = s ? strdup(s) : NULL;
    if (b) *n = strlen(b);
    mac_pop(pool);
    return b;
}

static void sys_pads(void) {
    static Id slot[PADS]; // so that a player keeps the same number when another one unplugs
    static int tried;
    if (!mac_class) return; // no window
    if (!tried) {
        tried = 1;
        dlopen("/System/Library/Frameworks/GameController.framework/GameController", RTLD_LAZY);
    }
    Id kind = CLASS("GCController");
    if (!kind) return;
    void *pool = mac_push();
    Id all = SEND0(Id, kind, "controllers");
    unsigned long n = SEND0(unsigned long, all, "count");
    for (int i = 0; i < PADS; i++)
        if (slot[i] && !SEND1(bool, all, "containsObject:", Id, slot[i])) slot[i] = NULL;
    for (unsigned long k = 0; k < n; k++) {
        Id c = SEND1(Id, all, "objectAtIndex:", unsigned long, k);
        int at = 0, empty = -1;
        for (; at < PADS && slot[at] != c; at++)
            if (!slot[at] && empty < 0) empty = at;
        if (at == PADS && empty >= 0) slot[empty] = c;
    }
    for (int i = 0; i < PADS; i++) {
        Pad *p = &game.raw[i];
        Id g = slot[i] ? SEND0(Id, slot[i], "extendedGamepad") : NULL;
        p->here = g != NULL;
        if (!g) continue;
        static const char *const names[12] = {"buttonA", "buttonB", "buttonX", "buttonY", "leftShoulder", "rightShoulder", "leftTrigger", "rightTrigger",
                                              "leftThumbstickButton", "rightThumbstickButton", "buttonOptions", "buttonMenu"};
        static const char *const ways[4] = {"left", "right", "up", "down"};
        Id cross = SEND0(Id, g, "dpad"), sticks[2] = {SEND0(Id, g, "leftThumbstick"), SEND0(Id, g, "rightThumbstick")};
        p->down = 0;
        for (int k = 0; k < PAD_BUTTONS; k++) {
            Id from = k < 12 ? g : cross;
            const char *name = k < 12 ? names[k] : ways[k - 12];
            Id b = from && SEND1(bool, from, "respondsToSelector:", Id, mac_sel(name)) ? SEND0(Id, from, name) : NULL;
            if (b && SEND0(bool, b, "isPressed")) p->down |= 1u << k;
        }
        for (int k = 0; k < 4; k++) p->stick[k] = SEND0(float, SEND0(Id, sticks[k / 2], k % 2 ? "yAxis" : "xAxis"), "value") * (k % 2 ? -1 : 1);
    }
    mac_pop(pool);
}

typedef struct {
    uint32_t n;
    struct {
        uint32_t parts, size;
        void *data;
    } list[1];
} MacSound;
static int32_t mac_need(void *arg, uint32_t *flags, const void *when, uint32_t bus, uint32_t n, MacSound *to) {
    (void)arg, (void)flags, (void)when, (void)bus;
    if (to->n > 0 && to->list[0].data) sound_mix(to->list[0].data, (int)(n < to->list[0].size / 8 ? n : to->list[0].size / 8));
    return 0;
}
static int sys_sound_start(void) {
    void *lib = dlopen("/System/Library/Frameworks/AudioToolbox.framework/AudioToolbox", RTLD_LAZY), *unit = NULL;
    void *(*find)(void *, const void *);
    int32_t (*make)(void *, void **), (*set)(void *, uint32_t, uint32_t, uint32_t, const void *, uint32_t), (*ready)(void *), (*start)(void *);
#define SOUND(to, name) (*(void **)&to = lib ? dlsym(lib, name) : NULL)
    if (!SOUND(find, "AudioComponentFindNext") || !SOUND(make, "AudioComponentInstanceNew") || !SOUND(set, "AudioUnitSetProperty") || !SOUND(ready, "AudioUnitInitialize") || !SOUND(start, "AudioOutputUnitStart")) return 0;
    uint32_t what[5] = {'auou', 'def ', 'appl', 0, 0}; // the sound card that the user chose
    struct {
        double rate;
        uint32_t id, flags, packet, frames, frame, parts, bits, zero;
    } form = {SOUND_RATE, 'lpcm', 9, 8, 1, 8, 2, 32, 0}; // numbers from -1 to 1
    struct {
        void *call, *arg;
    } call = {(void *)mac_need, NULL};
    void *card = find(NULL, what);
    return card && !make(card, &unit) && !set(unit, 8, 1, 0, &form, sizeof form) && !set(unit, 23, 1, 0, &call, sizeof call) && !ready(unit) && !start(unit);
}

#elif defined __wasm__
// ---------------------------------------------------------------- game: a web page
// The other half is in runtime/page.js: it calls the functions `page_...` between two images.

PAGE(open) void page_open(const char *title, size_t n, int w, int h, int follow); // calls page_size
PAGE(show) void page_show(const uint32_t *px, int w, int h);
PAGE(close) void page_close(void);
PAGE(full) void page_full(int on);
PAGE(copy) void page_copy(const char *text, size_t n);
PAGE(paste) int page_paste(void); // puts it in `given`. 0: nothing
PAGE(sound) void page_sound(void); // from now on, the page calls page_mix

FOR_PAGE(size) void page_size(int w, int h, double base) {
    game.base = base;
    game_event_size(w, h);
}
FOR_PAGE(key) void page_key(int k, int down, int shortcut) {
    game.shortcut = (uint8_t)shortcut;
    game_event_key(k, down);
}
FOR_PAGE(text) void page_text(void) { game_event_text(given); }
FOR_PAGE(mouse) void page_mouse(double x, double y) { game_event_mouse(x, y); }
FOR_PAGE(button) void page_button(int which, int down) { game_event_button(which, down); }
FOR_PAGE(wheel) void page_wheel(double notches) { game_event_wheel(notches); }
FOR_PAGE(away) void page_away(void) { game_event_away(); }
FOR_PAGE(pad) void page_pad(int player, int here, uint32_t down, double x, double y, double x2, double y2) {
    game.raw[player] = (Pad){.here = here, .down = down, .stick = {x, y, x2, y2}};
}
FOR_PAGE(asked) uint64_t page_asked(void) { return asked; }
FOR_PAGE(typing) int page_typing(void) { return game.typing; }
FOR_PAGE(writing) int page_writing(void) { return game.writing; }
FOR_PAGE(mix) float *page_mix(int n) { // 1024 pairs at most
    static float b[2048];
    sound_mix(b, n);
    return b;
}

static void sys_open(const char *title, int line) {
    (void)line;
    page_open(title, strlen(title), game.w, game.h, game.follow);
}
static void sys_show(void) { // red comes first in a page
    static uint32_t *b;
    static size_t room;
    size_t n = (size_t)game.pw * (size_t)game.ph;
    if (n > room) {
        free(b);
        if (!(b = malloc((room = n) * 4))) out_of_memory();
    }
    for (size_t i = 0; i < n; i++) {
        uint32_t c = game.px[i];
        b[i] = 0xff000000u | (c & 0xff00) | (c >> 16 & 0xff) | (c & 0xff) << 16;
    }
    page_show(b, game.pw, game.ph);
}
static void sys_events(void) {}
static void sys_wait(double most) { (void)most; }
static void sys_close(void) { page_close(); }
static void sys_share(void (*what)(size_t band), size_t n) { // a page has one core
    for (size_t i = 0; i < n; i++) what(i);
}
static void sys_full_screen(int on) { page_full(on); }
static void sys_copy(const char *text, size_t n) { page_copy(text, n); }
static char *sys_paste(size_t *n) {
    if (!page_paste()) return NULL;
    char *b = given;
    *n = given_n;
    given = NULL;
    return b;
}
static void sys_pads(void) {} // the page brings them
static void sys_sound_lock(int on) { (void)on; }
static int sys_sound_start(void) {
    page_sound();
    return 1;
}

#elif !defined _WIN32
// ---------------------------------------------------------------- game: Linux
// Talks to the screen directly (the X11 way, that Wayland systems understand too), so the
// program needs no library.
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <spawn.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>
extern char **environ;

static struct {
    int fd;
    uint32_t root, window, pen, close_atom, utf8, clipboard, property, targets;
    uint32_t *keysyms;
    int first_key, per_key, keys;
    uint8_t depth;
    size_t most;          // the longest request, in bytes
    uint8_t (*later)[32]; // what happened while we were waiting for an answer
    int later_n, later_max;
    char *copied;
    size_t copied_n;
} x11;

static int x_write(const void *p, size_t n) {
    for (const char *b = p; n;) {
        ssize_t w = send(x11.fd, b, n, MSG_NOSIGNAL);
        if (w < 0 && errno == EINTR) continue;
        if (w <= 0) return 0;
        b += w;
        n -= (size_t)w;
    }
    return 1;
}
static int x_read(void *p, size_t n) {
    for (char *b = p; n;) {
        ssize_t r = recv(x11.fd, b, n, 0);
        if (r < 0 && errno == EINTR) continue;
        if (r <= 0) return 0;
        b += r;
        n -= (size_t)r;
    }
    return 1;
}
static void x_later(const uint8_t *e) {
    if (x11.later_n == x11.later_max) {
        x11.later_max = x11.later_max * 2 + 16;
        x11.later = realloc(x11.later, (size_t)x11.later_max * 32);
        if (!x11.later) out_of_memory();
    }
    memcpy(x11.later[x11.later_n++], e, 32);
}
// The answer to the last question, that had this number.
static uint8_t *x_answer(int question, size_t *size) {
    for (;;) {
        uint8_t head[32];
        if (!x_read(head, 32)) return NULL;
        if (head[0] == 0) { // a mistake, maybe of an older question
            if (head[10] == question) return NULL;
            continue;
        }
        if (head[0] != 1) {
            x_later(head);
            continue;
        }
        uint32_t more;
        memcpy(&more, head + 4, 4);
        *size = 32 + (size_t)more * 4;
        uint8_t *b = malloc(*size);
        if (!b) out_of_memory();
        memcpy(b, head, 32);
        if (x_read(b + 32, *size - 32)) return b;
        free(b);
        return NULL;
    }
}
static uint32_t x_atom(const char *name) {
    uint8_t b[64] = {16, 0};
    uint16_t n = (uint16_t)strlen(name), len = (uint16_t)(2 + (n + 3) / 4);
    memcpy(b + 2, &len, 2);
    memcpy(b + 4, &n, 2);
    memcpy(b + 8, name, n);
    if (!x_write(b, (size_t)len * 4)) return 0;
    size_t size;
    uint8_t *a = x_answer(16, &size);
    uint32_t v = 0;
    if (a) memcpy(&v, a + 8, 4);
    free(a);
    return v;
}
static int x_property(uint32_t window, uint32_t name, uint32_t type, int bits, const void *data, size_t n) {
    size_t bytes = n * (size_t)bits / 8, words = 6 + (bytes + 3) / 4;
    if (words > 65535 || words * 4 > x11.most) return 0;
    uint32_t head[6] = {18 | (uint32_t)words << 16, window, name, type, (uint32_t)bits, (uint32_t)n};
    return x_write(head, 24) && x_write(data, bytes) && x_write("\0\0\0", (4 - bytes % 4) % 4);
}
static size_t x_cookie(int screen, char *out) { // the secret that lets the programs of this user in
    char path[600];
    const char *f = getenv("XAUTHORITY"), *home = getenv("HOME");
    if (f) snprintf(path, sizeof path, "%s", f);
    else snprintf(path, sizeof path, "%s/.Xauthority", home ? home : "");
    FILE *h = fopen(path, "rb");
    if (!h) return 0;
    char part[4][512], number[16];
    snprintf(number, sizeof number, "%d", screen);
    size_t found = 0;
    for (;;) {
        int c = fgetc(h), len[4], bad = 0;
        if (c == EOF || fgetc(h) == EOF) break;
        for (int i = 0; i < 4; i++) { // address, screen, kind, secret
            int a = fgetc(h), b = fgetc(h);
            len[i] = a << 8 | b;
            if (b == EOF || len[i] > 511 || fread(part[i], 1, (size_t)len[i], h) != (size_t)len[i]) {
                bad = 1;
                break;
            }
            part[i][len[i]] = 0;
        }
        if (bad) break;
        if ((len[1] && strcmp(part[1], number)) || strcmp(part[2], "MIT-MAGIC-COOKIE-1") || len[3] > 64) continue;
        found = (size_t)len[3];
        memcpy(out, part[3], found);
        break;
    }
    fclose(h);
    return found;
}
static int x_connect(int screen) {
    struct sockaddr_un a = {.sun_family = AF_UNIX};
    for (int hidden = 0; hidden < 2; hidden++) { // a file, or a name that starts with 0
        int n = snprintf(a.sun_path + hidden, sizeof a.sun_path - 1, "/tmp/.X11-unix/X%d", screen);
        if (hidden) a.sun_path[0] = 0;
        int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
        if (fd < 0) return -1;
        if (!connect(fd, (struct sockaddr *)&a, (socklen_t)(offsetof(struct sockaddr_un, sun_path) + (size_t)n + (size_t)(!hidden || 1)))) return fd;
        close(fd);
    }
    return -1;
}
static int x_keyboard(void) { // what is written on the keys
    uint32_t ask_keys[] = {101 | 2 << 16, (uint32_t)x11.first_key | (uint32_t)x11.keys << 8};
    size_t got;
    uint8_t *a = x_write(ask_keys, sizeof ask_keys) ? x_answer(101, &got) : NULL;
    if (!a || !a[1] || got < 32 + (size_t)x11.keys * a[1] * 4) {
        free(a);
        return 0;
    }
    x11.per_key = a[1];
    free(x11.keysyms);
    if (!(x11.keysyms = malloc(got))) out_of_memory();
    memcpy(x11.keysyms, a + 32, got - 32);
    free(a);
    return 1;
}
static void x_hints(int fixed) {
    uint32_t w = (uint32_t)game.w, h = (uint32_t)game.h, hints[18] = {fixed ? 1 << 4 | 1 << 5 : 0, 0, 0, 0, 0, w, h, w, h};
    if (watched.again) hints[0] |= 1 | 1 << 9, hints[17] = 10; // exactly at this place, without counting its borders
    x_property(x11.window, 40, 41, 32, hints, 18);
}
static void sys_open(const char *title, int line) {
    const char *display = getenv("DISPLAY"), *at = display ? strchr(display, ':') : NULL;
    if (!at) fail(line, "there is no screen here to open a window (DISPLAY is not set)");
    int screen = atoi(at + 1);
    if ((x11.fd = x_connect(screen)) < 0) fail(line, "can't reach the screen \"%s\"", display);
    char secret[64];
    size_t n = x_cookie(screen, secret);
    uint8_t hello[12 + 20 + 64] = {'l', 0, 11, 0, 0, 0};
    size_t size = 12;
    if (n) {
        hello[6] = 18;
        hello[8] = (uint8_t)n;
        memcpy(hello + 12, "MIT-MAGIC-COOKIE-1", 18);
        memcpy(hello + 32, secret, n);
        size = 32 + ((n + 3) & ~(size_t)3);
    }
    uint8_t head[8];
    uint16_t words;
    if (!x_write(hello, size) || !x_read(head, 8)) fail(line, "the screen doesn't answer");
    memcpy(&words, head + 6, 2);
    uint8_t *info = calloc(1, (size_t)words * 4 + 64);
    if (!info) out_of_memory();
    if (!x_read(info, (size_t)words * 4) || head[0] != 1) fail(line, "the screen says no (%.100s)", head[0] == 0 ? (char *)info : "");
    uint32_t base, visual;
    uint16_t vendor, longest;
    memcpy(&base, info + 4, 4);
    memcpy(&vendor, info + 16, 2);
    memcpy(&longest, info + 18, 2);
    int formats = info[21];
    x11.first_key = info[26];
    x11.keys = info[27] - info[26] + 1;
    x11.most = (size_t)longest * 4;
    const uint8_t *root = info + 32 + ((vendor + 3u) & ~3u) + formats * 8;
    memcpy(&x11.root, root, 4);
    memcpy(&visual, root + 32, 4);
    x11.depth = root[38];
    uint16_t sw, sh;
    memcpy(&sw, root + 20, 2);
    memcpy(&sh, root + 22, 2);
    if (x11.depth != 24 && x11.depth != 32) fail(line, "this screen has too few colors");
    free(info);
    x11.window = base;
    x11.pen = base + 1;
    int left = (sw - game.w) / 2, top = (sh - game.h) / 2;
    uint32_t place = (uint32_t)(left > 0 ? left : 0) | (uint32_t)(top > 0 ? top : 0) << 16, room = (uint32_t)game.w | (uint32_t)game.h << 16;
    int *old = watched.place;
    if (watched.again) place = ((uint32_t)old[0] & 0xffff) | (uint32_t)old[1] << 16;
    if (old[2]) room = (uint32_t)old[2] | (uint32_t)old[3] << 16;
    uint32_t wanted = 1 | 2 | 4 | 8 | 64 | 1u << 15 | 1u << 17 | 1u << 21; // keys, buttons, mouse, shown again, size, focus
    uint32_t make[] = {1 | 10 << 16 | (uint32_t)x11.depth << 8, x11.window, x11.root, place, room, 1u << 16, visual, 1 << 1 | 1 << 11, game.follow ? 0xffffff : 0, wanted};
    uint32_t pen[] = {55 | 4 << 16, x11.pen, x11.window, 0}, map[] = {8 | 2 << 16, x11.window};
    x_write(make, sizeof make);
    x_write(pen, sizeof pen);
    x11.utf8 = x_atom("UTF8_STRING");
    x11.clipboard = x_atom("CLIPBOARD");
    x11.targets = x_atom("TARGETS");
    x11.property = x_atom("COLIBRI");
    x11.close_atom = x_atom("WM_DELETE_WINDOW");
    x_property(x11.window, 39, x11.utf8, 8, title, strlen(title));
    x_property(x11.window, x_atom("_NET_WM_NAME"), x11.utf8, 8, title, strlen(title));
    x_property(x11.window, x_atom("WM_PROTOCOLS"), 4, 32, &x11.close_atom, 1);
    x_hints(!game.follow);
    if (!x_keyboard()) fail(line, "the screen doesn't know the keyboard");
    uint32_t never = 0; // the user did nothing in this window: the keyboard stays where it is
    if (watched.again) x_property(x11.window, x_atom("_NET_WM_USER_TIME"), 6, 32, &never, 1);
    if (!x_write(map, sizeof map)) fail(line, "can't open a window");
    if (old[2]) game_event_size(old[2], old[3]);
    else game_event_size(game.w, game.h);
}
static int sys_place(int *place) {
    uint32_t ask[4] = {40 | 4 << 16, x11.window, x11.root, 0};
    size_t n;
    uint8_t *a = x_write(ask, sizeof ask) ? x_answer(40, &n) : NULL;
    if (!a) return 0;
    int16_t at[2];
    memcpy(at, a + 12, 4);
    free(a);
    place[0] = at[0], place[1] = at[1];
    return 1;
}
static int x_key(int code) {
    int i = code - x11.first_key;
    if (i < 0 || i >= x11.keys) return -1;
    for (int k = 0; k < x11.per_key && k < 2; k++) {
        uint32_t s = x11.keysyms[i * x11.per_key + k];
        switch (s) {
        case 0xff51: case 0xff96: return KEY_LEFT;
        case 0xff53: case 0xff98: return KEY_RIGHT;
        case 0xff52: case 0xff97: return KEY_UP;
        case 0xff54: case 0xff99: return KEY_DOWN;
        case 0x20: return KEY_SPACE;
        case 0xff0d: case 0xff8d: return KEY_ENTER;
        case 0xff1b: return KEY_ESCAPE;
        case 0xff09: return KEY_TAB;
        case 0xff08: return KEY_BACKSPACE;
        case 0xffff: case 0xff9f: return KEY_DELETE;
        case 0xff50: case 0xff95: return KEY_HOME;
        case 0xff57: case 0xff9c: return KEY_END;
        case 0xff55: case 0xff9a: return KEY_PAGEUP;
        case 0xff56: case 0xff9b: return KEY_PAGEDOWN;
        case 0xffe1: case 0xffe2: return KEY_SHIFT;
        case 0xffe3: case 0xffe4: return KEY_CTRL;
        }
        if (s < 128 && key_of_letter(s) >= 0) return key_of_letter(s); // on a French keyboard, digits come second
    }
    return -1;
}
// X11 has its own numbers for the letters, older than Unicode.
static uint32_t x_letter(uint32_t s) {
    static const uint16_t latin[3][96] = {u"Ą˘Ł¤ĽŚ§¨ŠŞŤŹ\u00adŽŻ°ą˛ł´ľśˇ¸šşťź˝žżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙",
                                         u"Ħ˘£¤ Ĥ§¨İŞĞĴ\u00ad Ż°ħ²³´µĥ·¸ışğĵ½ żÀÁÂ ÄĊĈÇÈÉÊËÌÍÎÏ ÑÒÓÔĠÖ×ĜÙÚÛÜŬŜßàáâ äċĉçèéêëìíîï ñòóôġö÷ĝùúûüŭŝ˙",
                                         u"ĄĸŖ¤ĨĻ§¨ŠĒĢŦ\u00adŽ¯°ą˛ŗ´ĩļˇ¸šēģŧŊžŋĀÁÂÃÄÅÆĮČÉĘËĖÍÎĪĐŅŌĶÔÕÖ×ØŲÚÛÜŨŪßāáâãäåæįčéęëėíîīđņōķôõö÷øųúûüũū˙"};
    static const uint16_t russian[96] = u"ђѓёєѕіїјљњћќґўџ№ЂЃЁЄЅІЇЈЉЊЋЌҐЎЏюабцдефгхийклмнопярстужвьызшэщчъЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ";
    static const uint16_t greek[96] = u"ΆΈΉΊΪ ΌΎΫ Ώ  ΅― άέήίϊΐόύϋΰώ     ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣ ΤΥΦΧΨΩ       αβγδεζηθικλμνξοπρσςτυφχψω";
    uint32_t low = s & 255, page = s >> 8;
    if (s >= 0x01000100 && s <= 0x0110ffff) return s & 0xffffff;
    if ((s >= 0x20 && s < 0x7f) || (s >= 0xa0 && s < 0x100) || s == 0x20ac) return s;
    if (s >= 0xffaa && s <= 0xffb9) return s & 0x7f; // the digits and the signs on the right side of the keyboard
    if (s == 0x13bc || s == 0x13bd) return s - 0x13bc + 0x152; // OE and oe
    if (s == 0x13be) return 0x178;
    uint32_t c = low < 0xa1 ? 0 : page >= 1 && page <= 3 ? latin[page - 1][low - 0xa1] : page == 6 ? russian[low - 0xa1] : page == 7 ? greek[low - 0xa1] : 0;
    if (page == 5 && low >= 0xac && low <= 0xf2) c = low + 0x560; // Arabic
    if (page == 0xc && low >= 0xe0 && low <= 0xfa) c = low + 0x4f0; // Hebrew
    if (page == 0xd && low >= 0xa1 && low <= 0xf9) c = low + 0xd60; // Thai
    return c == ' ' ? 0 : c;
}
static uint32_t x_sym(int code, unsigned with) { // the sign that a key gives with shift, AltGr...
    int i = code - x11.first_key, n = x11.per_key, shift = with & 1, group = (with >> 13 & 3) > 0 && n > 2 ? 2 : 0;
    if (i < 0 || i >= x11.keys) return 0;
    const uint32_t *k = x11.keysyms + i * n;
#define KEY_AT(at) ((at) < n ? k[at] : 0)
    if (with & 0x80) { // AltGr
        uint32_t s = KEY_AT(4 + group + shift);
        if (!s) s = KEY_AT(4 + group);
        if (!s && !group) s = KEY_AT(2 + shift);
        if (s) return s;
    }
    if (group && !KEY_AT(2) && !KEY_AT(3)) group = 0;
    uint32_t a = KEY_AT(group), b = KEY_AT(group + 1), la = x_letter(a), lb = x_letter(b);
    if (!b && la >= 'a' && la <= 'z') lb = la - 32, b = lb;
    if (b >= 0xff80 && b <= 0xffb9) shift ^= with >> 4 & 1; // digits on the right side, when "Num Lock" is on
    else if (with & 2 && la > 'Z' && (la - lb == 32 || la - lb == 1 || la - lb == 80)) shift ^= 1; // "Caps Lock"
    return shift && b ? b : a;
}
static void x_utf8(uint32_t c) {
    char b[5] = {0};
    if (c < 0x80) b[0] = (char)c;
    else if (c < 0x800) b[0] = (char)(0xC0 | c >> 6), b[1] = (char)(0x80 | (c & 63));
    else if (c < 0x10000) b[0] = (char)(0xE0 | c >> 12), b[1] = (char)(0x80 | (c >> 6 & 63)), b[2] = (char)(0x80 | (c & 63));
    else b[0] = (char)(0xF0 | c >> 18), b[1] = (char)(0x80 | (c >> 12 & 63)), b[2] = (char)(0x80 | (c >> 6 & 63)), b[3] = (char)(0x80 | (c & 63));
    game_event_text(b);
}
static void x_type(int code, unsigned with) {
    // the accents that wait for the next letter: alone, then each letter and what it becomes
    static const uint16_t *const accents[13] = {
        u"`aàeèiìoòuùAÀEÈIÌOÒUÙ", u"´aáeéiíoóuúyýcćnńsśzźlĺrŕAÁEÉIÍOÓUÚYÝCĆNŃSŚZŹLĹRŔ", u"^aâeêiîoôuûyŷcĉgĝsŝhĥjĵwŵAÂEÊIÎOÔUÛYŶCĈGĜSŜHĤJĴWŴ",
        u"~aãiĩoõuũnñAÃIĨOÕUŨNÑ", u"¯aāeēiīoōuūAĀEĒIĪOŌUŪ", u"˘aăeĕiĭoŏuŭgğAĂEĔIĬOŎUŬGĞ", u"˙eėcċgġzżEĖIİCĊGĠZŻ", u"¨aäeëiïoöuüyÿAÄEËIÏOÖUÜYŸ",
        u"°aåuůAÅUŮ", u"˝oőuűOŐUŰ", u"ˇeěcčnňsšzždďlľrřtťEĚCČNŇSŠZŽDĎLĽRŘTŤ", u"¸cçgģnņsşkķlļrŗtţCÇGĢNŅSŞKĶLĻRŖTŢ", u"˛aąeęiįuųAĄEĘIĮUŲ"};
    static const uint16_t *wait;
    uint32_t s = x_sym(code, with);
    if (s >= 0xfe50 && s <= 0xfe5c) {
        if (wait) x_utf8(wait[0]);
        wait = wait == accents[s - 0xfe50] ? NULL : accents[s - 0xfe50];
        return;
    }
    uint32_t c = x_letter(s);
    if (!c || with & 4) return;
    if (wait) {
        const uint16_t *w = wait;
        wait = NULL;
        for (int i = 1; w[i]; i += 2)
            if (w[i] == c) {
                x_utf8(w[i + 1]);
                return;
            }
        x_utf8(w[0]);
        if (c == ' ') return;
    }
    x_utf8(c);
}
static void x_give(const uint8_t *e) { // another program asks for what was copied
    uint32_t q[6], answer[8] = {31};
    memcpy(q, e + 4, 24); // time, owner, who asks, which clipboard, in which form, where to put it
    if (!q[5]) q[5] = q[4];
    uint32_t forms[2] = {x11.targets, x11.utf8};
    int ok = q[4] == x11.targets ? x_property(q[2], q[5], 4, 32, forms, 2) : q[4] == x11.utf8 && x_property(q[2], q[5], x11.utf8, 8, x11.copied, x11.copied_n);
    answer[1] = q[0], answer[2] = q[2], answer[3] = q[3], answer[4] = q[4], answer[5] = ok ? q[5] : 0;
    uint32_t send_it[3] = {25 | 11 << 16, q[2], 0};
    x_write(send_it, 12);
    x_write(answer, 32);
}
static uint8_t x_up; // a key that went up: when it goes down again at the same time, it only repeats
static uint32_t x_up_time;
static void x_event(const uint8_t *e) {
    int kind = e[0] & 127;
    uint32_t time;
    int16_t x, y;
    uint16_t with, w, h;
    memcpy(&time, e + 4, 4);
    memcpy(&x, e + 24, 2);
    memcpy(&y, e + 26, 2);
    memcpy(&with, e + 28, 2);
    if (x_up && !(kind == 2 && e[1] == x_up && time - x_up_time < 2)) game_event_key(x_key(x_up), 0);
    x_up = 0;
    if (kind == 2) {
        game.shortcut = (with & 4) != 0;
        game_event_key(x_key(e[1]), 1);
        if (game.typing) x_type(e[1], with);
    } else if (kind == 3) {
        x_up = e[1];
        x_up_time = time;
    } else if (kind >= 4 && kind <= 6) {
        game_event_mouse(x, y);
        int button = e[1] == 1 ? 0 : e[1] == 3 ? 1 : e[1] == 2 ? 2 : -1;
        if (kind < 6 && button >= 0) game_event_button(button, kind == 4);
        if (kind == 4 && (e[1] == 4 || e[1] == 5)) game_event_wheel(e[1] == 5 ? 1 : -1);
    } else if (kind == 10) game_event_away();
    else if (kind == 22) {
        memcpy(&w, e + 20, 2);
        memcpy(&h, e + 22, 2);
        game_event_size(w, h);
    } else if (kind == 30) x_give(e);
    else if (kind == 34) x_keyboard();
    else if (kind == 33) {
        uint32_t what;
        memcpy(&what, e + 12, 4);
        if (what == x11.close_atom) game.closed = 1;
    }
}
static int x_ready(double most) {
    struct pollfd p = {.fd = x11.fd, .events = POLLIN};
    return poll(&p, 1, (int)(most * 1000)) > 0;
}
static void sys_events(void) {
    for (;;) {
        uint8_t e[32];
        if (x11.later_n) {
            memcpy(e, x11.later[0], 32);
            memmove(x11.later[0], x11.later[1], (size_t)--x11.later_n * 32);
        } else if (!x_ready(0)) break;
        else if (!x_read(e, 32)) { // the screen is gone
            game.closed = 1;
            return;
        }
        if (e[0] > 1) x_event(e);
    }
    if (x_up) game_event_key(x_key(x_up), 0);
    x_up = 0;
}
static void sys_wait(double most) {
    if (!x11.later_n) x_ready(most);
}
static void sys_show(void) {
    size_t row = (size_t)game.pw * 4, rows = (x11.most - 24) / row;
    if (!rows) return;
    for (size_t y = 0; y < (size_t)game.ph; y += rows) { // one request can't be longer than x11.most
        size_t n = (size_t)game.ph - y < rows ? (size_t)game.ph - y : rows;
        uint32_t head[6] = {72 | 2 << 8 | (uint32_t)(6 + n * row / 4) << 16, x11.window, x11.pen, (uint32_t)game.pw | (uint32_t)n << 16,
                            (uint32_t)game.px_x | (uint32_t)(y + (size_t)game.px_y) << 16, (uint32_t)x11.depth << 8};
        if (!x_write(head, 24) || !x_write(game.px + y * (size_t)game.pw, n * row)) {
            game.closed = 1;
            return;
        }
    }
}
static void sys_close(void) { close(x11.fd); }

static struct {
    pthread_mutex_t door;
    pthread_cond_t work, done;
    void (*what)(size_t band);
    size_t next, n, busy;
} share = {.door = PTHREAD_MUTEX_INITIALIZER, .work = PTHREAD_COND_INITIALIZER, .done = PTHREAD_COND_INITIALIZER};
static void share_turns(void) { // with the door locked
    while (share.next < share.n) {
        size_t i = share.next++;
        share.busy++;
        pthread_mutex_unlock(&share.door);
        SPEED_HELP();
        share.what(i);
        pthread_mutex_lock(&share.door);
        if (!--share.busy && share.next == share.n) pthread_cond_signal(&share.done);
    }
}
static void *share_worker(void *arg) {
    pthread_mutex_lock(&share.door);
    for (;;) {
        share_turns();
        pthread_cond_wait(&share.work, &share.door);
    }
    return arg;
}
static void sys_share(void (*what)(size_t band), size_t n) {
    static int workers = -1;
    SPEED_GIVE();
    pthread_mutex_lock(&share.door);
    if (workers < 0) {
        long cores = sysconf(_SC_NPROCESSORS_ONLN);
        for (workers = 0; workers < cores - 1 && workers < 15; workers++) {
            pthread_t t;
            if (pthread_create(&t, NULL, share_worker, NULL)) break;
            pthread_detach(t);
        }
    }
    share.what = what, share.next = 0, share.n = n;
    pthread_cond_broadcast(&share.work);
    share_turns();
    while (share.busy) pthread_cond_wait(&share.done, &share.door);
    pthread_mutex_unlock(&share.door);
}

static void sys_full_screen(int on) { // the desktop does it
    if (!game.follow) x_hints(!on);
    uint32_t m[11] = {25 | 11 << 16, x11.root, 1u << 19 | 1u << 20, 33 | 32 << 8, x11.window, x_atom("_NET_WM_STATE"), (uint32_t)on, x_atom("_NET_WM_STATE_FULLSCREEN"), 0, 1, 0};
    x_write(m, sizeof m);
}

static void sys_copy(const char *text, size_t n) { // the text stays here until another program asks for it
    free(x11.copied);
    if (!(x11.copied = malloc(n + 1))) out_of_memory();
    memcpy(x11.copied, text, n);
    x11.copied_n = n;
    uint32_t own[] = {22 | 4 << 16, x11.window, x11.clipboard, 0};
    x_write(own, sizeof own);
}
static char *sys_paste(size_t *n) {
    uint32_t ask_it[] = {24 | 6 << 16, x11.window, x11.clipboard, x11.utf8, x11.property, 0};
    x_write(ask_it, sizeof ask_it);
    for (double end = now_seconds() + .5; now_seconds() < end;) {
        uint8_t e[32];
        uint32_t where;
        if (!x_ready(.05)) continue;
        if (!x_read(e, 32)) return NULL;
        if ((e[0] & 127) == 30) x_give(e); // we ask ourselves
        else if ((e[0] & 127) != 31) {
            if (e[0] > 1) x_later(e);
        } else {
            memcpy(&where, e + 20, 4);
            if (!where) return NULL; // there is no text
            uint32_t read_it[] = {20 | 1 << 8 | 6 << 16, x11.window, x11.property, 0, 0, 1 << 20};
            size_t got;
            uint8_t *a = x_write(read_it, sizeof read_it) ? x_answer(20, &got) : NULL;
            char *b = NULL;
            uint32_t len = 0;
            if (a) memcpy(&len, a + 16, 4);
            if (a && a[1] == 8 && len <= got - 32 && (b = malloc((size_t)len + 1))) memcpy(b, a + 32, *n = len);
            free(a);
            return b;
        }
    }
    return NULL;
}

// Gamepads: the files /dev/input/js0, js1... tell each change.
typedef struct {
    int fd;
    uint8_t axis[64];
    uint16_t button[512]; // the system fills all of it
    int xbox, right_stick; // right_stick: it has its own axes, so z and rz are the two triggers
} LinuxPad;
static LinuxPad linux_pads[PADS] = {{-1}, {-1}, {-1}, {-1}};
static int pad_button(const LinuxPad *p, int code) { // the place in pad_names, or -1
    static const int8_t modern[] = {0, 1, -1, 3, 2, -1, 4, 5, 6, 7, 10, 11, -1, 8, 9}, old[] = {3, 1, 0, 2, 4, 5, 6, 7, 10, 11, 8, 9};
    if (code >= 0x130 && code < 0x130 + 15) {
        int k = modern[code - 0x130];
        return p->xbox && (k == 2 || k == 3) ? 5 - k : k; // the Xbox ones say x and y the other way round
    }
    if (code >= 0x120 && code < 0x120 + 12) return old[code - 0x120];
    if (code >= 0x220 && code < 0x224) return "\16\17\14\15"[code - 0x220];
    return -1;
}
static void pad_open(LinuxPad *p, int number) {
    char path[32], name[128] = "";
    uint8_t axes = 0, buttons = 0;
    snprintf(path, sizeof path, "/dev/input/js%d", number);
    if ((p->fd = open(path, O_RDONLY | O_NONBLOCK | O_CLOEXEC)) < 0) return;
    memset(p->axis, 255, sizeof p->axis);
    memset(p->button, 0, sizeof p->button);
    // the questions of <linux/joystick.h>: how many axes and buttons, its name, what each one is
    ioctl(p->fd, 0x80016a11, &axes);
    ioctl(p->fd, 0x80016a12, &buttons);
    ioctl(p->fd, 0x80006a13 | (sizeof name - 1) << 16, name);
    int known = ioctl(p->fd, 0x80406a32, p->axis) >= 0 && ioctl(p->fd, 0x84006a34, p->button) >= 0, first = 0;
    for (int i = 0; i < buttons; i++) first |= pad_button(p, p->button[i]) == 0;
    if (!known || !first || axes < 2) { // without a button "a": a mouse, a keyboard, a motion sensor...
        close(p->fd);
        p->fd = -1;
        return;
    }
    p->xbox = strcasestr(name, "x-box") || strcasestr(name, "xbox") || strcasestr(name, "microsoft");
    p->right_stick = 0;
    for (int i = 0; i < axes && i < 64; i++) p->right_stick |= p->axis[i] == 3;
}
static void sys_pads(void) {
    static int turn;
    int look = turn++ % 60 == 0;
    for (int i = 0; i < PADS; i++) {
        LinuxPad *l = &linux_pads[i];
        Pad *p = &game.raw[i];
        static int numbers[PADS] = {-1, -1, -1, -1};
        for (int n = 0; look && l->fd < 0 && n < 16; n++) {
            int used = 0;
            for (int k = 0; k < PADS; k++) used |= linux_pads[k].fd >= 0 && numbers[k] == n;
            if (used) continue;
            pad_open(l, n);
            numbers[i] = n;
            memset(p, 0, sizeof *p);
        }
        p->here = l->fd >= 0;
        if (!p->here) continue;
        struct {
            uint32_t time;
            int16_t value;
            uint8_t type, number;
        } e;
        ssize_t got;
        while ((got = read(l->fd, &e, sizeof e)) == sizeof e) {
            int kind = e.type & 127, what = kind == 2 && e.number < 64 ? l->axis[e.number] : -1, b = -1, on = e.value > 0;
            if (kind == 1) b = pad_button(l, l->button[e.number]);
            else if (what == 0 || what == 1) p->stick[what] = e.value / 32767.0;
            else if (what == (l->right_stick ? 3 : 2)) p->stick[2] = e.value / 32767.0;
            else if (what == (l->right_stick ? 4 : 5)) p->stick[3] = e.value / 32767.0;
            else if (what == 2) b = 6;
            else if (what == 5) b = 7;
            else if (what == 16 || what == 17) { // the cross
                int first = what == 16 ? 12 : 14;
                pad_event(p, first, e.value < 0);
                pad_event(p, first + 1, e.value > 0);
            }
            if (b >= 0) pad_event(p, b, on);
        }
        if (got == 0 || (got < 0 && errno != EAGAIN && errno != EINTR)) { // unplugged
            close(l->fd);
            l->fd = -1;
            p->here = 0;
        }
    }
}

// The sound goes to a small program of the system, that reads it from a pipe: ours has no library
// for the sound card. Without such a program, there is no sound.
static int linux_sound_open(int *next, pid_t *who) { // the first of the programs that starts, or -1
    static const char *const players[][12] = {
        {"pacat", "--playback", "--raw", "--format=s16le", "--rate=44100", "--channels=2", "--latency-msec=40", "--client-name=Colibri", NULL},
        {"pw-cat", "--playback", "--raw", "--format=s16", "--rate=44100", "--channels=2", "--latency=40ms", "-", NULL},
        {"aplay", "-q", "-t", "raw", "-f", "S16_LE", "-r", "44100", "-c", "2", "--buffer-time=60000", NULL}};
    while (*next < 3) {
        const char *const *player = players[(*next)++];
        int pipes[2];
        if (pipe2(pipes, O_CLOEXEC)) return -1;
        posix_spawn_file_actions_t a;
        posix_spawnattr_t b;
        sigset_t none;
        sigemptyset(&none);
        posix_spawn_file_actions_init(&a);
        posix_spawn_file_actions_adddup2(&a, pipes[0], 0);
        posix_spawn_file_actions_addopen(&a, 1, "/dev/null", O_WRONLY, 0);
        posix_spawn_file_actions_addopen(&a, 2, "/dev/null", O_WRONLY, 0);
        posix_spawnattr_init(&b);
        posix_spawnattr_setflags(&b, POSIX_SPAWN_SETSIGMASK);
        posix_spawnattr_setsigmask(&b, &none);
        int bad = posix_spawnp(who, player[0], &a, &b, (char **)player, environ);
        posix_spawn_file_actions_destroy(&a);
        posix_spawnattr_destroy(&b);
        close(pipes[0]);
        if (!bad) {
            fcntl(pipes[1], F_SETPIPE_SZ, 4096); // a long pipe would be a long delay
            return pipes[1];
        }
        close(pipes[1]);
    }
    return -1;
}
static void *linux_sound(void *arg) {
    pid_t who = 0;
    int next = 0, fd = linux_sound_open(&next, &who);
    (void)arg;
    sigset_t broken; // when the player stops, `write` tells it: the program must not die
    sigemptyset(&broken);
    sigaddset(&broken, SIGPIPE);
    pthread_sigmask(SIG_BLOCK, &broken, NULL);
    while (fd >= 0) {
        int16_t b[512];
        sound_mix16(b, 256);
        for (size_t at = 0; at < sizeof b;) {
            ssize_t w = write(fd, (char *)b + at, sizeof b - at);
            if (w < 0 && errno == EINTR) continue;
            if (w <= 0) { // it could not reach the sound card: try the next one
                close(fd);
                waitpid(who, NULL, 0);
                fd = linux_sound_open(&next, &who);
                break;
            }
            at += (size_t)w;
        }
    }
    return NULL;
}
static int sys_sound_start(void) {
    pthread_t t;
    if (pthread_create(&t, NULL, linux_sound, NULL)) return 0;
    pthread_detach(t);
    return 1;
}
#endif

#include "../window.h"
#include "renderer.h"
#include <imm.h>
#include <memory>

static unsigned keyCode(WPARAM key) {
    switch (key) {
    case VK_LEFT:
        return WUI_LEFT;
    case VK_RIGHT:
        return WUI_RIGHT;
    case VK_UP:
        return WUI_TOP;
    case VK_DOWN:
        return WUI_BOTTOM;
    case VK_HOME:
        return WUI_HOME;
    case VK_END:
        return WUI_END;
    case VK_PRIOR:
        return WUI_PREV;
    case VK_NEXT:
        return WUI_NEXT;
    case VK_RETURN:
        return WUI_RETURN;
    case VK_ESCAPE:
        return WUI_ESC;
    case VK_BACK:
        return WUI_BACKSPACE;
    case VK_DELETE:
        return WUI_DELETE;
    case VK_TAB:
        return WUI_TAB;
    case VK_SPACE:
        return WUI_SPACE;
    default:
        return (unsigned)key + 256;
    }
}
struct WuiWindow : WuiRenderer {
    WuiHost binding{};
    const WuiHost *app = &binding;
    uint64_t serial = 0;
    bool alive = true;
    ~WuiWindow() {
        if (binding.state)
            binding.destroy(binding.state);
    }
    WuiRect caret{};
    bool tracking = false, pressed = false, composing = false;
    wchar_t surrogate = 0;
    void send(int kind, unsigned code = 0, float dx = 0, float dy = 0, const char *s = nullptr,
              size_t len = 0) {
        unsigned mods = (GetKeyState(VK_SHIFT) < 0) | (GetKeyState(VK_CONTROL) < 0 ? 2 : 0) |
                        (GetKeyState(VK_MENU) < 0 ? 4 : 0) |
                        ((GetKeyState(VK_LWIN) < 0 || GetKeyState(VK_RWIN) < 0) ? 8 : 0);
        int result = app->event(app->state, kind, code, mods, x, y, dx, dy, s, len);
        if (result == WUI_REDRAW) {
            WuiRect d = app->damage(app->state);
            RECT dirty = {(LONG)floor(d.x * scale), (LONG)floor(d.y * scale),
                          (LONG)ceil((d.x + d.w) * scale), (LONG)ceil((d.y + d.h) * scale)};
            InvalidateRect(hwnd, retained && canvas && d.w > 0 && d.h > 0 ? &dirty : nullptr,
                           FALSE);
        }
        if (result == WUI_QUIT && kind != WUI_CLOSE)
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
    void input(int kind, const wchar_t *s, int len) {
        int bytes = WideCharToMultiByte(CP_UTF8, 0, s, len, nullptr, 0, nullptr, nullptr);
        string utf8(bytes, 0);
        if (bytes)
            WideCharToMultiByte(CP_UTF8, 0, s, len, utf8.data(), bytes, nullptr, nullptr);
        send(kind, 0, 0, 0, utf8.data(), utf8.size());
    }
    void emit(Draw &d) {
        if (d.op == 9 || d.op == 10) {
            auto b = brush(d.color);
            if (!b)
                return;
            if (d.op == 9)
                canvas->DrawLine(D2D1::Point2F(d.x, d.y), D2D1::Point2F(d.w, d.h), b, d.size);
            else {
                b->SetOpacity(d.size);
                canvas->FillRectangle(D2D1::RectF(d.x, d.y, d.x + d.w, d.y + d.h), b);
                b->SetOpacity(1.f);
            }
            release(b);
            return;
        }
        if (d.op == 11)
            d.op = 6;
        run(d);
    }
    void position(HIMC im) {
        COMPOSITIONFORM f = {};
        f.dwStyle = CFS_POINT;
        f.ptCurrentPos = {(LONG)(caret.x * scale), (LONG)(caret.y * scale)};
        ImmSetCompositionWindow(im, &f);
        CANDIDATEFORM cf = {};
        cf.dwStyle = CFS_CANDIDATEPOS;
        cf.ptCurrentPos = {(LONG)(caret.x * scale), (LONG)((caret.y + caret.h) * scale)};
        ImmSetCandidateWindow(im, &cf);
    }
    void resize() {
        RECT r{};
        GetClientRect(hwnd, &r);
        reset();
        int result = app->event(app->state, WUI_RESIZE, 0, 0, r.right / scale, r.bottom / scale,
                                scale, 0, nullptr, 0);
        if (result == WUI_QUIT)
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        InvalidateRect(hwnd, nullptr, FALSE);
    }
    LRESULT message(UINT m, WPARAM k, LPARAM l) {
        switch (m) {
        case WM_GETMINMAXINFO: {
            RECT r = {0, 0, (LONG)ceil(app->min_width * scale),
                      (LONG)ceil(app->min_height * scale)};
            AdjustWindowRectExForDpi(&r, WS_OVERLAPPEDWINDOW, FALSE, 0, (UINT)(scale * 96));
            ((MINMAXINFO *)l)->ptMinTrackSize = {r.right - r.left, r.bottom - r.top};
            return 0;
        }
        case WM_SIZE:
            if (k == SIZE_MINIMIZED) {
                reset();
                size_t old = slots;
                limitText(0);
                slots = old;
            } else
                resize();
            return 0;
        case WM_DPICHANGED: {
            scale = LOWORD(k) / 96.f;
            RECT *r = (RECT *)l;
            SetWindowPos(hwnd, nullptr, r->left, r->top, r->right - r->left, r->bottom - r->top,
                         SWP_NOZORDER | SWP_NOACTIVATE);
            resize();
            return 0;
        }
        case WM_PAINT: {
            PAINTSTRUCT ps;
            BeginPaint(hwnd, &ps);
            bool full = !canvas;
            if (ready()) {
                auto size = canvas->GetSize();
                canvas->BeginDraw();
                RECT r = ps.rcPaint;
                WuiRect region = {0, 0, size.width, size.height};
                if (retained && !full)
                    region = {r.left / scale, r.top / scale, (r.right - r.left) / scale,
                              (r.bottom - r.top) / scale};
                canvas->PushAxisAlignedClip(
                    D2D1::RectF(region.x, region.y, region.x + region.w, region.y + region.h),
                    D2D1_ANTIALIAS_MODE_ALIASED);
                canvas->Clear(D2D1::ColorF(0xffffff));
                draw = true;
                app->draw(
                    app->state, this,
                    [](void *ctx, Draw *d) { static_cast<WuiWindow *>(ctx)->emit(*d); }, size.width,
                    size.height, scale, &caret, region);
                canvas->PopAxisAlignedClip();
                draw = false;
                HRESULT status = canvas->EndDraw();
                if (FAILED(status)) {
                    reset();
                    if (status == D2DERR_RECREATE_TARGET)
                        InvalidateRect(hwnd, nullptr, FALSE);
                }
            }
            EndPaint(hwnd, &ps);
            return 0;
        }
        case WM_LBUTTONDOWN:
        case WM_LBUTTONUP:
        case WM_MOUSEMOVE: {
            x = GET_X_LPARAM(l) / scale;
            y = GET_Y_LPARAM(l) / scale;
            if (m == WM_LBUTTONDOWN) {
                SetFocus(hwnd);
                SetCapture(hwnd);
                pressed = true;
                send(WUI_DOWN);
            } else if (m == WM_LBUTTONUP) {
                pressed = false;
                send(WUI_UP);
                if (GetCapture() == hwnd)
                    ReleaseCapture();
            } else {
                if (!tracking) {
                    TRACKMOUSEEVENT t = {sizeof(t), TME_LEAVE, hwnd, 0};
                    tracking = TrackMouseEvent(&t) != 0;
                }
                send(pressed ? WUI_DRAG : WUI_MOVE);
            }
            return 0;
        }
        case WM_MOUSELEAVE:
            tracking = false;
            send(WUI_LEAVE);
            return 0;
        case WM_CAPTURECHANGED:
            if (pressed) {
                pressed = false;
                send(WUI_CANCEL);
            }
            return 0;
        case WM_MOUSEWHEEL:
        case WM_MOUSEHWHEEL: {
            POINT p = {GET_X_LPARAM(l), GET_Y_LPARAM(l)};
            ScreenToClient(hwnd, &p);
            x = p.x / scale;
            y = p.y / scale;
            float delta = GET_WHEEL_DELTA_WPARAM(k) * 72.f / WHEEL_DELTA;
            send(WUI_SCROLL, 0, m == WM_MOUSEHWHEEL ? delta : 0, m == WM_MOUSEWHEEL ? -delta : 0);
            return 0;
        }
        case WM_SETFOCUS:
            send(WUI_FOCUS, 1);
            return 0;
        case WM_KILLFOCUS:
            surrogate = 0;
            send(WUI_FOCUS);
            return 0;
        case WM_KEYDOWN:
        case WM_KEYUP:
            if (k != VK_PROCESSKEY && !composing)
                send(m == WM_KEYDOWN ? WUI_KEY_DOWN : WUI_KEY_UP, keyCode(k));
            return 0;
        case WM_CHAR: {
            if (k >= 0xd800 && k <= 0xdbff) {
                surrogate = (wchar_t)k;
                return 0;
            }
            wchar_t pair[] = {surrogate, (wchar_t)k};
            surrogate = 0;
            if (k >= 32 && k != 127)
                input(WUI_TEXT, pair + (pair[0] ? 0 : 1), pair[0] ? 2 : 1);
            return 0;
        }
        case WM_IME_STARTCOMPOSITION:
        case WM_IME_COMPOSITION: {
            HIMC im = ImmGetContext(hwnd);
            if (!im)
                break;
            composing = true;
            position(im);
            if (m == WM_IME_COMPOSITION) {
                for (DWORD id : {GCS_RESULTSTR, GCS_COMPSTR}) {
                    if (!(l & id))
                        continue;
                    LONG bytes = ImmGetCompositionStringW(im, id, nullptr, 0);
                    if (bytes < 0 || bytes % 2 != 0)
                        continue;
                    wstring value(bytes / 2, 0);
                    if (bytes && ImmGetCompositionStringW(im, id, value.data(), bytes) != bytes)
                        continue;
                    input(id == GCS_RESULTSTR ? WUI_TEXT : WUI_COMPOSE, value.data(),
                          (int)value.size());
                }
            }
            ImmReleaseContext(hwnd, im);
            return 0;
        }
        case WM_IME_ENDCOMPOSITION:
            composing = false;
            send(WUI_COMPOSE);
            return 0;
        case WM_DESTROY:
            send(WUI_CLOSE);
            alive = false;
            return 0;
        }
        return DefWindowProcW(hwnd, m, k, l);
    }
};
static LRESULT CALLBACK dispatch(HWND window, UINT msg, WPARAM key, LPARAM param) {
    auto host = (WuiWindow *)GetWindowLongPtrW(window, GWLP_USERDATA);
    if (msg == WM_NCCREATE) {
        host = (WuiWindow *)((CREATESTRUCTW *)param)->lpCreateParams;
        SetWindowLongPtrW(window, GWLP_USERDATA, (LONG_PTR)host);
        host->hwnd = window;
    }
    return host ? host->message(msg, key, param) : DefWindowProcW(window, msg, key, param);
}
struct Manager {
    const WuiHost *factory;
    uint64_t next = 0;
    unsigned pending = 0;
    vector<unique_ptr<WuiWindow>> windows;
    WuiWindow *find(uint64_t id) {
        for (auto &w : windows)
            if (w && w->alive && w->serial == id)
                return w.get();
        return nullptr;
    }
    void rebalance() {
        for (auto &w : windows)
            w->limitText(factory->cache_bytes / windows.size());
    }
    bool open() {
        if (windows.size() >= factory->max_windows)
            return false;
        auto window = make_unique<WuiWindow>();
        auto &h = *window;
        if (!h.init())
            return false;
        h.serial = ++next;
        h.binding = *factory;
        h.binding.state = factory->create(factory->state, h.serial);
        h.retained = true;
        UINT dpi = GetDpiForSystem();
        h.scale = dpi / 96.f;
        RECT r = {0, 0, (LONG)ceil(factory->width * h.scale),
                  (LONG)ceil(factory->height * h.scale)};
        AdjustWindowRectExForDpi(&r, WS_OVERLAPPEDWINDOW, FALSE, 0, dpi);
        auto title = h.wide((const uint8_t *)factory->title, (int)strlen(factory->title));
        if (h.serial > 1)
            title += L" · " + to_wstring(h.serial);
        HWND win = CreateWindowW(L"WitchUI.Window", title.c_str(), WS_OVERLAPPEDWINDOW,
                                 CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top,
                                 nullptr, nullptr, GetModuleHandleW(nullptr), &h);
        if (!win)
            return false;
        windows.push_back(std::move(window));
        rebalance();
        ShowWindow(win, SW_SHOWNORMAL);
        return true;
    }
    void command(int cmd, uint64_t id) {
        if (cmd == WUI_NEW) {
            if (pending)
                --pending;
            open();
            return;
        }
        if (cmd == WUI_TRIM) {
            for (auto &w : windows)
                w->limitText(0);
            rebalance();
            return;
        }
        auto *h = find(id);
        if (!h)
            return;
        if (cmd == WUI_REMOVE)
            DestroyWindow(h->hwnd);
        if (cmd == WUI_REFRESH)
            InvalidateRect(h->hwnd, nullptr, FALSE);
        if (cmd == WUI_ACTIVATE) {
            if (IsIconic(h->hwnd))
                ShowWindow(h->hwnd, SW_RESTORE);
            SetForegroundWindow(h->hwnd);
        }
    }
    bool shortcut(MSG &msg) {
        if (msg.message != WM_KEYDOWN || GetKeyState(VK_CONTROL) >= 0)
            return false;
        for (size_t i = 0; i < windows.size(); i++) {
            auto &w = windows[i];
            if (w->hwnd != msg.hwnd)
                continue;
            switch (msg.wParam) {
            case 'N':
                if (factory->max_windows <= 1)
                    return false;
                if (!(msg.lParam & (1L << 30)))
                    wui_post(WUI_NEW, 0);
                return true;
            case 'W':
                wui_post(WUI_REMOVE, w->serial);
                return true;
            case VK_OEM_4:
            case VK_OEM_6: {
                auto n = windows.size();
                wui_post(WUI_ACTIVATE,
                         windows[(i + (msg.wParam == VK_OEM_4 ? n - 1 : 1)) % n]->serial);
                return true;
            }
            }
        }
        return false;
    }
};
static thread_local Manager *manager = nullptr;
static const UINT request = WM_APP + 42;
extern "C" int wui_post(int cmd, uint64_t id) {
    if (!manager)
        return 0;
    if (cmd == WUI_NEW) {
        if (manager->factory->max_windows < 2 ||
            manager->windows.size() + manager->pending >= manager->factory->max_windows)
            return 0;
    } else if (cmd != WUI_TRIM && !manager->find(id))
        return 0;
    if (!PostThreadMessageW(GetCurrentThreadId(), request, cmd, (LPARAM)id))
        return 0;
    if (cmd == WUI_NEW)
        ++manager->pending;
    return 1;
}
extern "C" int wui_run(const WuiHost *app) {
    if (manager)
        return 1;
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    WNDCLASSW cls = {};
    cls.hInstance = GetModuleHandleW(nullptr);
    cls.lpfnWndProc = dispatch;
    cls.lpszClassName = L"WitchUI.Window";
    cls.hCursor = LoadCursor(nullptr, IDC_ARROW);
    if (!RegisterClassW(&cls))
        return 2;
    Manager group{};
    group.factory = app;
    manager = &group;
    int rc = group.open() ? 0 : 3;
    MSG msg{};
    while (!group.windows.empty()) {
        int result = GetMessageW(&msg, nullptr, 0, 0);
        if (result <= 0) {
            if (result < 0)
                rc = 4;
            break;
        }
        if (!msg.hwnd && msg.message == request)
            group.command((int)msg.wParam, msg.lParam);
        else if (!group.shortcut(msg)) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        auto &ws = group.windows;
        size_t count = ws.size();
        ws.erase(remove_if(ws.begin(), ws.end(), [](auto &w) { return !w->alive; }), ws.end());
        if (count != ws.size())
            group.rebalance();
    }
    manager = nullptr;
    for (auto &w : group.windows)
        if (IsWindow(w->hwnd))
            DestroyWindow(w->hwnd);
    while (PeekMessageW(&msg, (HWND)-1, request, request, PM_REMOVE)) {
    }
    UnregisterClassW(cls.lpszClassName, cls.hInstance);
    return rc;
}

extern "C" int wui_copy_text(const uint8_t *bytes, size_t len) {
    auto s = WuiRenderer::wide(bytes, (int)len);
    size_t n = (s.size() + 1) * sizeof(wchar_t);
    auto mem = GlobalAlloc(GMEM_MOVEABLE, n);
    if (!mem)
        return 0;
    void *p = GlobalLock(mem);
    if (!p) {
        GlobalFree(mem);
        return 0;
    }
    memcpy(p, s.c_str(), n);
    GlobalUnlock(mem);
    bool ok = false;
    if (OpenClipboard(GetActiveWindow())) {
        ok = EmptyClipboard() && SetClipboardData(CF_UNICODETEXT, mem);
        CloseClipboard();
    }
    if (!ok)
        GlobalFree(mem);
    return ok;
}
extern "C" void wui_paste_text(void *ctx, void (*receive)(void *, const uint8_t *, size_t)) {
    if (!OpenClipboard(GetActiveWindow()))
        return;
    if (auto mem = GetClipboardData(CF_UNICODETEXT)) {
        if (auto s = (const wchar_t *)GlobalLock(mem)) {
            size_t count = wcsnlen(s, GlobalSize(mem) / sizeof(wchar_t));
            if (count && count <= 1048576) {
                int n =
                    WideCharToMultiByte(CP_UTF8, 0, s, (int)count, nullptr, 0, nullptr, nullptr);
                string out(n, 0);
                WideCharToMultiByte(CP_UTF8, 0, s, (int)count, out.data(), n, nullptr, nullptr);
                receive(ctx, (const uint8_t *)out.data(), n);
            }
            GlobalUnlock(mem);
        }
    }
    CloseClipboard();
}

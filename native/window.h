#pragma once
#define WUI_HOST_ABI 9u
#include "draw.h"
enum WuiEvent {
    WUI_RESIZE = 1,
    WUI_FOCUS,
    WUI_DOWN,
    WUI_DRAG,
    WUI_UP,
    WUI_MOVE,
    WUI_LEAVE,
    WUI_CANCEL,
    WUI_SCROLL,
    WUI_KEY_DOWN,
    WUI_KEY_UP,
    WUI_COMPOSE,
    WUI_TEXT,
    WUI_CLOSE,
    WUI_MAGNIFY,
    WUI_FILE, WUI_PRESSURE, WUI_TICK, WUI_SUSPEND, WUI_RESUME, WUI_IME, WUI_ACCESS
};
enum WuiKey {
    WUI_LEFT = 1,
    WUI_RIGHT,
    WUI_TOP,
    WUI_BOTTOM,
    WUI_HOME,
    WUI_END,
    WUI_PREV,
    WUI_NEXT,
    WUI_RETURN,
    WUI_ESC,
    WUI_BACKSPACE,
    WUI_DELETE,
    WUI_TAB,
    WUI_SPACE
};
enum { WUI_IDLE = 0, WUI_REDRAW = 1, WUI_QUIT = 2, WUI_ACTIVE = 4, WUI_COARSE = 8 };
typedef struct {
    float x, y, w, h;
} WuiRect;
typedef struct {
    WuiRect content;
    float delta;
} WuiScroll;
typedef struct {
    const char *bytes;
    size_t len;
    int64_t preedit, selection_length, replacement, replacement_length;
} WuiIme;
typedef struct {
    int64_t selected, length, marked, marked_length;
} WuiText;
typedef struct {
    uint32_t abi, host_size;
    void *state;
    int (*event)(void *, int, uint32_t, uint32_t, float, float, float, float, const char *, size_t);
    void (*draw)(void *, void *, Painter, float, float, float, WuiRect *, WuiRect, uint64_t,
                 int (*)(void *, const void *));
    size_t (*regions)(void *, WuiRect *, size_t);
    WuiRect (*damage)(void *);
    const char *title;
    float width, height, min_width, min_height;
    void *(*create)(void *, uint64_t);
    void (*destroy)(void *);
    unsigned max_windows;
    size_t cache_bytes;
    WuiScroll (*scroll)(void *);
    int (*retained)(void *);
    int (*text)(void *, WuiText *, void *, void (*)(void *, const char *, size_t));
#ifdef WUI_AX
    void (*attach)(void *, void *, uint64_t);
#endif
} WuiHost;
enum { WUI_NEW = 1, WUI_ACTIVATE, WUI_REMOVE, WUI_REFRESH, WUI_TRIM, WUI_PICK };
#ifdef __cplusplus
extern "C" {
#endif
int wui_run(const WuiHost *);
int wui_post(int cmd, uint64_t id);
#ifdef __cplusplus
}
#endif

#pragma once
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
    WUI_CLOSE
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
enum { WUI_IDLE = 0, WUI_REDRAW = 1, WUI_QUIT = 2 };
typedef struct {
    float x, y, w, h;
} WuiRect;
typedef struct {
    WuiRect content;
    float delta;
} WuiScroll;
typedef struct {
    void *state;
    int (*event)(void *, int, uint32_t, uint32_t, float, float, float, float, const char *, size_t);
    void (*draw)(void *, void *, Painter, float, float, float, WuiRect *, WuiRect);
    WuiRect (*damage)(void *);
    const char *title;
    float width, height, min_width, min_height;
    void *(*create)(void *, uint64_t);
    void (*destroy)(void *);
    unsigned max_windows;
    size_t cache_bytes;
    WuiScroll (*scroll)(void *);
} WuiHost;
enum { WUI_NEW = 1, WUI_ACTIVATE, WUI_REMOVE, WUI_REFRESH, WUI_TRIM };
#ifdef __cplusplus
extern "C" {
#endif
int wui_run(const WuiHost *);
int wui_post(int cmd, uint64_t id);
#ifdef __cplusplus
}
#endif

#pragma once
#include <stdint.h>
#include <stddef.h>
typedef struct {
    uint32_t a, b, flags, color;
} WuiStyle;
typedef struct {
    int32_t op;
    float x, y, w, h, size;
    uint32_t color, flags;
    const uint8_t *text;
    size_t len;
    const WuiStyle *styles;
    size_t count;
    int32_t anchor, head;
    float mx, my;
    // Callback returns UTF-16 hit, actual height and caret location.
    int32_t hit;
    float height, cx, cy;
} Draw;
typedef void (*Painter)(void *, Draw *);

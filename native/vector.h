#pragma once
#include "window.h"
// Synchronous extension table, ABI 9. No client pointers survive the callback.
typedef struct {
    float x, y;
} VPoint;
typedef struct {
    uint32_t kind;
    VPoint a, b, c;
} VElement;
typedef struct {
    float at;
    uint32_t rgba;
} VStop;
typedef struct {
    uint32_t op, rule, paint, color;
    uint64_t id;
    const VElement *elements;
    size_t count;
    const VStop *stops;
    size_t nstops;
    VPoint a, b;
    float radius, width;
    uint32_t cap, join;
    float miter, phase;
    const float *dashes;
    size_t ndash;
    float matrix[6];
    const uint8_t *pixels;
    uint32_t pw, ph, stride;
    WuiRect dest;
} WuiVector;
enum {
    VFILL = 1,
    VSTROKE,
    VPUSH,
    VPOP,
    VCLIP,
    VUNCLIP,
    VIMAGE,
    VTILE,
    VBEGIN,
    VEND,
    VOPACITY,
    VFLATTEN
};

#if defined(__cplusplus)
static_assert(sizeof(VElement) == 28 && sizeof(VStop) == 8 && sizeof(WuiVector) == 176,
              "vector ABI requires 64-bit layout");
#else
_Static_assert(sizeof(VElement) == 28 && sizeof(VStop) == 8 && sizeof(WuiVector) == 176,
               "vector ABI requires 64-bit layout");
#endif

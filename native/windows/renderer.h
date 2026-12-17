#pragma once
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#define UNICODE
#define _UNICODE
#include "../draw.h"
#include <algorithm>
#include <cmath>
#include <d2d1.h>
#include <dwrite.h>
#include <string>
#include <vector>
#include <windows.h>
#include <windowsx.h>
using namespace std;
template <class T> void release(T *&p) {
    if (p)
        p->Release();
    p = nullptr;
}
struct WuiRenderer {
    HWND hwnd = nullptr;
    ID2D1Factory *factory = nullptr;
    IDWriteFactory *text = nullptr;
    ID2D1HwndRenderTarget *canvas = nullptr;
    ID2D1Bitmap *image = nullptr;
    float scale = 1, x = -1, y = -1;
    bool draw = false;
    struct ColorSlot {
        UINT32 key = 0;
        ID2D1SolidColorBrush *value = nullptr;
    };
    ColorSlot palette[32]{};
    // Only unstyled, short layouts are retained. They never own target-specific
    // drawing effects. Direct-mapped entries compare the complete shape key.
    struct Entry {
        IDWriteTextLayout *layout = nullptr;
        uint32_t flags = 0;
        float width = 0, height = 0, size = 0;
        string bytes;
    };
    Entry entries[96];
    size_t slots = 96;
    bool retained = false;
    void limitText(size_t bytes) {
        slots = min<size_t>(96, bytes / 2048);
        for (size_t i = slots; i < 96; i++) {
            release(entries[i].layout);
            string().swap(entries[i].bytes);
        }
    }
    IDWriteTextLayout *layoutFor(Draw &d) {
        Entry *slot = nullptr;
        if (slots && !d.count && d.len && d.len <= 96) {
            uint32_t hash = d.flags + 17;
            for (size_t i = 0; i < d.len; i++)
                hash = hash * 33 + d.text[i];
            slot = &entries[hash % slots];
            if (slot->layout && slot->width == d.w && slot->height == d.h && slot->size == d.size &&
                slot->flags == d.flags && slot->bytes.size() == d.len &&
                !memcmp(slot->bytes.data(), d.text, d.len)) {
                slot->layout->AddRef();
                return slot->layout;
            }
        }
        auto s = wide(d.text, (int)d.len);
        IDWriteTextFormat *fmt = nullptr;
        if (FAILED(text->CreateTextFormat(
                d.flags & 4 ? L"Consolas" : L"Microsoft YaHei UI", nullptr,
                d.flags & 1 ? DWRITE_FONT_WEIGHT_SEMI_BOLD : DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, d.size, L"zh-CN", &fmt)))
            return nullptr;
        fmt->SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, d.h, (d.h + d.size * .74f) * .5f);
        IDWriteTextLayout *layout = nullptr;
        HRESULT result =
            text->CreateTextLayout(s.c_str(), (UINT32)s.size(), fmt, d.w, 1e6f, &layout);
        release(fmt);
        if (FAILED(result))
            return nullptr;
        if (d.flags & 16)
            layout->SetStrikethrough(TRUE, {0, (UINT32)s.size()});
        if (slot) {
            release(slot->layout);
            slot->layout = layout;
            layout->AddRef();
            slot->width = d.w;
            slot->height = d.h;
            slot->size = d.size;
            slot->flags = d.flags;
            slot->bytes.assign((const char *)d.text, d.len);
        }
        return layout;
    }
    void reset() {
        for (auto &slot : palette)
            release(slot.value);
        release(image);
        release(canvas);
    }
    ~WuiRenderer() {
        limitText(0);
        reset();
        release(text);
        release(factory);
    }
    bool init() {
        if (FAILED(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, &factory)))
            return false;
        return SUCCEEDED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory),
                                             (IUnknown **)&text));
    }
    bool ready() {
        if (canvas)
            return true;
        RECT rc;
        GetClientRect(hwnd, &rc);
        if (rc.right <= 0 || rc.bottom <= 0)
            return false;
        auto p = D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_SOFTWARE);
        p.dpiX = p.dpiY = scale * 96;
        if (FAILED(factory->CreateHwndRenderTarget(
                p,
                D2D1::HwndRenderTargetProperties(hwnd, D2D1::SizeU(rc.right, rc.bottom),
                                                 retained ? D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS
                                                          : D2D1_PRESENT_OPTIONS_NONE),
                &canvas)))
            return false;
        return true;
    }
    ID2D1SolidColorBrush *brush(UINT32 c) {
        auto &slot = palette[(c ^ (c >> 8) ^ (c >> 16)) & 31];
        if (!slot.value || slot.key != c) {
            release(slot.value);
            if (FAILED(canvas->CreateSolidColorBrush(D2D1::ColorF(c), &slot.value)))
                return nullptr;
            slot.key = c;
        }
        slot.value->AddRef();
        return slot.value;
    }
    void box(float x, float y, float w, float h, UINT32 c, float r = 0) {
        auto b = brush(c);
        if (!b)
            return;
        auto a = D2D1::RectF(x, y, x + w, y + h);
        if (r)
            canvas->FillRoundedRectangle(D2D1::RoundedRect(a, r, r), b);
        else
            canvas->FillRectangle(a, b);
        release(b);
    }
    static wstring wide(const uint8_t *p, int n) {
        if (!n)
            return {};
        int k = MultiByteToWideChar(CP_UTF8, 0, (const char *)p, n, NULL, 0);
        wstring str(k, L' ');
        MultiByteToWideChar(CP_UTF8, 0, (const char *)p, n, str.data(), k);
        return str;
    }
    void run(Draw &d) {
        if (d.op != 2 && d.op != 6 && d.op != 7) {
            if (!draw)
                return;
            auto rect = D2D1::RectF(d.x, d.y, d.x + d.w, d.y + d.h);
            if (d.op == 1 || d.op == 8)
                box(d.x, d.y, d.w, d.h, d.color, d.size);
            if (d.op == 3 && d.text) {
                ID2D1Bitmap *b = nullptr;
                if (SUCCEEDED(canvas->CreateBitmap(
                        D2D1::SizeU(d.len, d.flags), d.text, d.len * 4,
                        D2D1::BitmapProperties(D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM,
                                                                 D2D1_ALPHA_MODE_PREMULTIPLIED)),
                        &b))) {
                    canvas->DrawBitmap(b, rect);
                    release(b);
                }
            } else if (d.op == 3 && image)
                canvas->DrawBitmap(image, rect);
            if (d.op == 4)
                canvas->PushAxisAlignedClip(rect, D2D1_ANTIALIAS_MODE_ALIASED);
            if (d.op == 5)
                canvas->PopAxisAlignedClip();
            return;
        }
        bool ink = draw && d.op == 2;
        d.height = d.h;
        d.hit = 0;
        d.cx = d.x;
        d.cy = d.y;
        IDWriteTextLayout *l = layoutFor(d);
        if (!l)
            return;
        for (size_t i = 0; i < d.count; i++) {
            auto t = d.styles[i];
            DWRITE_TEXT_RANGE r = {t.a, t.b - t.a};
            if (t.flags & 1)
                l->SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, r);
            if (t.flags & 2)
                l->SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r);
            if (t.flags & 4)
                l->SetFontFamilyName(L"Consolas", r);
            if (t.flags & 4)
                l->SetFontSize(d.size * .875f, r);
            if (t.flags & 768) {
                IDWriteTypography *ty = nullptr;
                if (SUCCEEDED(text->CreateTypography(&ty))) {
                    ty->AddFontFeature({(t.flags & 256) ? DWRITE_FONT_FEATURE_TAG_SUPERSCRIPT
                                                        : DWRITE_FONT_FEATURE_TAG_SUBSCRIPT,
                                        1});
                    l->SetTypography(ty, r);
                    release(ty);
                }
            }
            if (t.flags & 16)
                l->SetStrikethrough(TRUE, r);
            if (t.flags & 32)
                l->SetUnderline(TRUE, r);
            if (ink && (t.color || (t.flags & 4))) {
                auto b = brush(t.color ? t.color : 0xb04a39);
                if (b)
                    l->SetDrawingEffect(b, r);
                release(b);
            }
        }
        DWRITE_TEXT_METRICS m = {};
        l->GetMetrics(&m);
        if (d.op == 7) {
            d.cx = m.widthIncludingTrailingWhitespace;
            release(l);
            return;
        }
        d.height = max(d.h, m.height);
        BOOL trail = FALSE, in = FALSE;
        DWRITE_HIT_TEST_METRICS hit = {};
        l->HitTestPoint(d.mx - d.x, d.my - d.y, &trail, &in, &hit);
        d.hit = hit.textPosition + (trail ? hit.length : 0);
        if (d.head >= 0) {
            float cx = 0, cy = 0;
            l->HitTestTextPosition(d.head, FALSE, &cx, &cy, &hit);
            d.cx = d.x + cx;
            d.cy = d.y + cy;
        }
        if (ink) {
            auto shade = [&](UINT32 a, UINT32 b, UINT32 color) {
                if (a >= b)
                    return;
                UINT32 n = 0;
                l->HitTestTextRange(a, b - a, d.x, d.y, nullptr, 0, &n);
                if (!n)
                    return;
                vector<DWRITE_HIT_TEST_METRICS> boxes(n);
                if (SUCCEEDED(l->HitTestTextRange(a, b - a, d.x, d.y, boxes.data(), n, &n)))
                    for (auto &v : boxes)
                        box(v.left, v.top, v.width, v.height, color);
            };
            for (size_t i = 0; i < d.count; i++) {
                auto t = d.styles[i];
                if (t.flags & 12)
                    shade(t.a, t.b, t.flags & 8 ? 0xfaf3e3 : 0xf4f3f1);
            }
            if (d.head >= 0)
                shade(min(d.head, d.anchor), max(d.head, d.anchor), 0xc7e7fb);
            auto b = brush(d.color);
            if (b)
                canvas->DrawTextLayout(D2D1::Point2F(d.x, d.y), l, b);
            release(b);
            if (d.head >= 0 && d.head == d.anchor && GetFocus() == hwnd)
                box(d.cx, d.cy + 2, 1.5f, d.h - 4, 0x196bba);
        }
        release(l);
    }
};

#pragma once
#include "renderer.h"
#ifndef WUI_VECTOR
using VectorHost = WuiRenderer;
#define WUI_VECTOR_FN nullptr
#else
#include "../vector.h"
#include <cfloat>
// Direct2D path geometries are independent of the target. Brushes, layers
// and uploaded images are scoped to the current target and synchronous pass.
struct VectorHost : WuiRenderer {
    struct Slot {
        uint64_t id = 0;
        uint32_t rule = 0;
        ID2D1PathGeometry *path = nullptr;
    };
    Slot slots2d[64]{};
    D2D1::Matrix3x2F matrixStack[32];
    unsigned depth = 0;
    void trimGeometry() {
        for (auto &s : slots2d)
            release(s.path);
    }
    ~VectorHost() { trimGeometry(); }
    static D2D1_POINT_2F pt(VPoint p) { return D2D1::Point2F(p.x, p.y); }
    static D2D1_COLOR_F rgba(uint32_t c) { return D2D1::ColorF(c >> 8, (c & 255) / 255.f); }
    ID2D1PathGeometry *geometry(const WuiVector &v) {
        auto &slot = slots2d[v.id % 64];
        if (slot.path && slot.id == v.id && slot.rule == v.rule) {
            slot.path->AddRef();
            return slot.path;
        }
        ID2D1PathGeometry *path = nullptr;
        if (FAILED(factory->CreatePathGeometry(&path)))
            return nullptr;
        ID2D1GeometrySink *sink = nullptr;
        if (FAILED(path->Open(&sink))) {
            release(path);
            return nullptr;
        }
        sink->SetFillMode(v.rule ? D2D1_FILL_MODE_ALTERNATE : D2D1_FILL_MODE_WINDING);
        bool active = false;
        for (size_t i = 0; i < v.count; i++) {
            auto e = v.elements[i];
            switch (e.kind) {
            case 0:
                if (active)
                    sink->EndFigure(D2D1_FIGURE_END_OPEN);
                sink->BeginFigure(pt(e.a), D2D1_FIGURE_BEGIN_FILLED);
                active = true;
                break;
            case 1:
                sink->AddLine(pt(e.a));
                break;
            case 2:
                sink->AddQuadraticBezier(D2D1::QuadraticBezierSegment(pt(e.a), pt(e.b)));
                break;
            case 3:
                sink->AddBezier(D2D1::BezierSegment(pt(e.a), pt(e.b), pt(e.c)));
                break;
            case 4:
                sink->EndFigure(D2D1_FIGURE_END_CLOSED);
                active = false;
                break;
            }
        }
        if (active)
            sink->EndFigure(D2D1_FIGURE_END_OPEN);
        HRESULT status = sink->Close();
        release(sink);
        if (FAILED(status)) {
            release(path);
            return nullptr;
        }
        if (v.count <= 32) {
            release(slot.path);
            slot.id = v.id;
            slot.rule = v.rule;
            slot.path = path;
            path->AddRef();
        }
        return path;
    }
    ID2D1Brush *vectorBrush(const WuiVector &v) {
        if (v.paint == 0) {
            if ((v.color & 255) == 255)
                return brush(v.color >> 8);
            ID2D1SolidColorBrush *b = nullptr;
            canvas->CreateSolidColorBrush(rgba(v.color), &b);
            return b;
        }
        D2D1_GRADIENT_STOP stops[64];
        for (size_t i = 0; i < v.nstops; i++)
            stops[i] = {v.stops[i].at, rgba(v.stops[i].rgba)};
        ID2D1GradientStopCollection *collection = nullptr;
        if (FAILED(canvas->CreateGradientStopCollection(stops, (UINT32)v.nstops, &collection)))
            return nullptr;
        ID2D1Brush *out = nullptr;
        if (v.paint == 1) {
            ID2D1LinearGradientBrush *b = nullptr;
            canvas->CreateLinearGradientBrush(D2D1::LinearGradientBrushProperties(pt(v.a), pt(v.b)),
                                              collection, &b);
            out = b;
        } else {
            ID2D1RadialGradientBrush *b = nullptr;
            canvas->CreateRadialGradientBrush(
                D2D1::RadialGradientBrushProperties(pt(v.a), D2D1::Point2F(), v.radius, v.radius),
                collection, &b);
            out = b;
        }
        release(collection);
        return out;
    }
    int vectorCommand(const WuiVector &v) {
        if (!canvas || !draw)
            return 1;
        switch (v.op) {
        case VOPACITY: {
            auto r = v.dest;
            ID2D1Layer *layer = nullptr;
            if (FAILED(canvas->CreateLayer(nullptr, &layer)))
                return 1;
            auto spec = D2D1::LayerParameters(D2D1::RectF(r.x, r.y, r.x + r.w, r.y + r.h));
            spec.opacity = v.width;
            canvas->PushLayer(spec, layer);
            release(layer);
            return 0;
        }
        case VFLATTEN:
            canvas->PopLayer();
            return 0;
        case VPUSH: {
            if (depth >= 32)
                return 1;
            auto &prev = matrixStack[depth++];
            canvas->GetTransform(&prev);
            auto m = v.matrix;
            canvas->SetTransform(D2D1::Matrix3x2F(m[0], m[1], m[2], m[3], m[4], m[5]) * prev);
            return 0;
        }
        case VPOP:
            if (!depth)
                return 1;
            canvas->SetTransform(matrixStack[--depth]);
            return 0;
        case VUNCLIP:
            canvas->PopLayer();
            return 0;
        case VTILE:
        case VIMAGE: {
            ID2D1Bitmap *b = nullptr;
            if (FAILED(canvas->CreateBitmap(
                    D2D1::SizeU(v.pw, v.ph), v.pixels, v.stride,
                    D2D1::BitmapProperties(D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM,
                                                             D2D1_ALPHA_MODE_PREMULTIPLIED)),
                    &b)))
                return 1;
            auto r = v.dest;
            if (v.op == VTILE) {
                ID2D1BitmapBrush *tile = nullptr;
                auto props =
                    D2D1::BitmapBrushProperties(D2D1_EXTEND_MODE_WRAP, D2D1_EXTEND_MODE_WRAP);
                auto matrix = D2D1::Matrix3x2F::Scale(r.w / v.pw, r.h / v.ph) *
                              D2D1::Matrix3x2F::Translation(r.x, r.y);
                auto hr =
                    canvas->CreateBitmapBrush(b, props, D2D1::BrushProperties(1.f, matrix), &tile);
                if (SUCCEEDED(hr)) {
                    D2D1::Matrix3x2F inv;
                    canvas->GetTransform(&inv);
                    if (inv.Invert()) {
                        auto size = canvas->GetSize();
                        auto bounds = D2D1::RectF(FLT_MAX, FLT_MAX, -FLT_MAX, -FLT_MAX);
                        for (float x : {0.f, size.width})
                            for (float y : {0.f, size.height}) {
                                auto a = inv.TransformPoint(D2D1::Point2F(x, y));
                                bounds.left = min(bounds.left, a.x);
                                bounds.right = max(bounds.right, a.x);
                                bounds.top = min(bounds.top, a.y);
                                bounds.bottom = max(bounds.bottom, a.y);
                            }
                        canvas->FillRectangle(bounds, tile);
                    }
                    release(tile);
                }
                release(b);
                return FAILED(hr) ? 1 : 0;
            }
            canvas->DrawBitmap(b, D2D1::RectF(r.x, r.y, r.x + r.w, r.y + r.h));
            release(b);
            return 0;
        }
        }
        auto path = geometry(v);
        if (!path)
            return 1;
        if (v.op == VCLIP) {
            ID2D1Layer *layer = nullptr;
            if (FAILED(canvas->CreateLayer(nullptr, &layer))) {
                release(path);
                return 1;
            }
            canvas->PushLayer(D2D1::LayerParameters(D2D1::InfiniteRect(), path), layer);
            release(layer);
            release(path);
            return 0;
        }
        auto b = vectorBrush(v);
        if (!b) {
            release(path);
            return 1;
        }
        int rc = 0;
        if (v.op == VFILL)
            canvas->FillGeometry(path, b);
        else {
            ID2D1StrokeStyle *style = nullptr;
            const D2D1_CAP_STYLE caps[] = {D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND,
                                           D2D1_CAP_STYLE_SQUARE};
            const D2D1_LINE_JOIN joins[] = {D2D1_LINE_JOIN_MITER, D2D1_LINE_JOIN_ROUND,
                                            D2D1_LINE_JOIN_BEVEL};
            auto cap = caps[v.cap];
            auto spec = D2D1::StrokeStyleProperties(
                cap, cap, cap, joins[v.join], v.miter,
                v.ndash ? D2D1_DASH_STYLE_CUSTOM : D2D1_DASH_STYLE_SOLID, v.phase / v.width);
            float lengths[64];
            for (size_t i = 0; i < v.ndash; i++)
                lengths[i] = v.dashes[i] / v.width;
            if (SUCCEEDED(factory->CreateStrokeStyle(spec, v.ndash ? lengths : nullptr,
                                                     (UINT32)v.ndash, &style))) {
                canvas->DrawGeometry(path, b, v.width, style);
                release(style);
            } else
                rc = 1;
        }
        release(path);
        release(b);
        return rc;
    }
};
#define WUI_VECTOR_FN                                                                              \
    [](void *ctx, const void *cmd) {                                                               \
        return static_cast<WuiWindow *>(ctx)->vectorCommand(*static_cast<const WuiVector *>(cmd)); \
    }
#endif

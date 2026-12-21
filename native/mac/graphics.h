#pragma once
#include "raster.h"
#ifndef WUI_VECTOR
#define WUI_VECTOR_FN NULL
static void clearGeometry(void) {}
#else
#include "../vector.h"
#define WUI_VECTOR_FN vectorCommand
// A bounded main-thread cache shared across windows. Large dynamic paths bypass it.
typedef struct {
    uint64_t id;
    CGPathRef path;
} Geometry;
static Geometry paths[64];
static uint64_t tileKey;
static CGImageRef tileImage;
static void clearGeometry(void) {
    if (tileImage) {
        CGImageRelease(tileImage);
        tileImage = NULL;
    }
    for (unsigned i = 0; i < 64; i++) {
        if (paths[i].path)
            CGPathRelease(paths[i].path);
        paths[i] = (Geometry){0};
    }
}
static CGPathRef makePath(const WuiVector *v) {
    Geometry *g = &paths[v->id % 64];
    if (g->path && g->id == v->id)
        return CGPathRetain(g->path);
    CGMutablePathRef path = CGPathCreateMutable();
    if (!path)
        return NULL;
    for (size_t i = 0; i < v->count; ++i) {
        VElement e = v->elements[i];
        switch (e.kind) {
        case 0:
            CGPathMoveToPoint(path, NULL, e.a.x, e.a.y);
            break;
        case 1:
            CGPathAddLineToPoint(path, NULL, e.a.x, e.a.y);
            break;
        case 2:
            CGPathAddQuadCurveToPoint(path, NULL, e.a.x, e.a.y, e.b.x, e.b.y);
            break;
        case 3:
            CGPathAddCurveToPoint(path, NULL, e.a.x, e.a.y, e.b.x, e.b.y, e.c.x, e.c.y);
            break;
        case 4:
            CGPathCloseSubpath(path);
            break;
        }
    }
    if (v->count <= 32) {
        if (g->path)
            CGPathRelease(g->path);
        g->id = v->id;
        g->path = CGPathRetain(path);
    }
    return path;
}
static CGImageRef bitmap(const WuiVector *v) {
    if (tileImage && v->id == tileKey)
        return CGImageRetain(tileImage);
    CFDataRef copy = CFDataCreate(NULL, v->pixels, (CFIndex)v->ph * v->stride);
    if (!copy)
        return NULL;
    CGDataProviderRef data = CGDataProviderCreateWithCFData(copy);
    CFRelease(copy);
    if (!data)
        return NULL;
    CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef img = CGImageCreate(v->pw, v->ph, 8, 32, v->stride, cs,
                                   kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst,
                                   data, NULL, true, kCGRenderingIntentDefault);
    CGColorSpaceRelease(cs);
    CGDataProviderRelease(data);
    if (img && (size_t)v->ph * v->stride <= 128 * 1024) {
        if (tileImage)
            CGImageRelease(tileImage);
        tileKey = v->id;
        tileImage = CGImageRetain(img);
    }
    return img;
}
static int imageCommand(CGContextRef c, const WuiVector *v) {
    CGImageRef img = bitmap(v);
    if (!img)
        return 1;
    CGContextSaveGState(c);
    CGContextTranslateCTM(c, v->dest.x, v->dest.y + v->dest.h);
    CGContextScaleCTM(c, 1, -1);
    CGRect dest = CGRectMake(0, 0, v->dest.w, v->dest.h);
    if (v->op == VTILE)
        CGContextDrawTiledImage(c, dest, img);
    else
        CGContextDrawImage(c, dest, img);
    CGContextRestoreGState(c);
    CGImageRelease(img);
    return 0;
}
static int vectorCommand(void *ctx, const void *ptr) {
    CGContextRef c = ((Canvas *)ctx)->ctx;
    const WuiVector *v = ptr;
    Canvas *surface = ctx;
    if (surface->planes && (v->op == VBEGIN || v->op == VEND || (!c && v->op == VTILE)))
        return surface->compose(ctx, ptr);
    if (v->op == VBEGIN)
        return 3;
    if (!c)
        return 1;
    if (v->op == VOPACITY) {
        CGRect r = CGRectMake(v->dest.x, v->dest.y, v->dest.w, v->dest.h);
        CGRect device = CGContextConvertRectToDeviceSpace(c, r);
        if (device.size.width * device.size.height > 4194304)
            return 1;
        CGContextSaveGState(c);
        CGContextClipToRect(c, r);
        CGContextSetAlpha(c, v->width);
        CGContextBeginTransparencyLayerWithRect(c, r, NULL);
        return 0;
    }
    if (v->op == VFLATTEN) {
        CGContextEndTransparencyLayer(c);
        CGContextRestoreGState(c);
        return 0;
    }
    if (v->op == VPUSH) {
        const float *m = v->matrix;
        CGContextSaveGState(c);
        CGContextConcatCTM(c, CGAffineTransformMake(m[0], m[1], m[2], m[3], m[4], m[5]));
        return 0;
    }
    if (v->op == VPOP || v->op == VUNCLIP) {
        CGContextRestoreGState(c);
        return 0;
    }
    if (v->op == VIMAGE || v->op == VTILE)
        return imageCommand(c, v);
    CGPathRef path = makePath(v);
    if (!path)
        return 1;
    CGContextSaveGState(c);
    CGContextBeginPath(c);
    CGContextAddPath(c, path);
    CGPathRelease(path);
    if (v->op == VCLIP) {
        if (v->rule)
            CGContextEOClip(c);
        else
            CGContextClip(c);
        return 0;
    }
    if (v->op == VSTROKE) {
        CGContextSetLineWidth(c, v->width);
        CGContextSetLineCap(c, (CGLineCap)v->cap);
        CGContextSetLineJoin(c, (CGLineJoin)v->join);
        CGContextSetMiterLimit(c, v->miter);
        CGFloat dash[64];
        for (size_t i = 0; i < v->ndash; i++)
            dash[i] = v->dashes[i];
        CGContextSetLineDash(c, v->phase, dash, v->ndash);
    }
    int status = 0;
    if (!v->paint) {
        uint32_t t = v->color;
        CGFloat r = (t >> 24) / 255., g = ((t >> 16) & 255) / 255., b = ((t >> 8) & 255) / 255.,
                a = (t & 255) / 255.;
        if (v->op == VSTROKE) {
            CGContextSetRGBStrokeColor(c, r, g, b, a);
            CGContextStrokePath(c);
        } else {
            CGContextSetRGBFillColor(c, r, g, b, a);
            if (v->rule)
                CGContextEOFillPath(c);
            else
                CGContextFillPath(c);
        }
    } else {
        if (v->op == VSTROKE)
            CGContextReplacePathWithStrokedPath(c);
        if (v->rule)
            CGContextEOClip(c);
        else
            CGContextClip(c);
        CGFloat colors[256], positions[64];
        for (size_t i = 0; i < v->nstops; i++) {
            positions[i] = v->stops[i].at;
            for (int j = 0; j < 4; j++)
                colors[4 * i + j] = ((v->stops[i].rgba >> (24 - 8 * j)) & 255) / 255.;
        }
        CGColorSpaceRef cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGGradientRef gradient =
            CGGradientCreateWithColorComponents(cs, colors, positions, v->nstops);
        CGColorSpaceRelease(cs);
        CGPoint a = CGPointMake(v->a.x, v->a.y);
        CGGradientDrawingOptions flags =
            kCGGradientDrawsBeforeStartLocation | kCGGradientDrawsAfterEndLocation;
        if (gradient) {
            if (v->paint == 1)
                CGContextDrawLinearGradient(c, gradient, a, CGPointMake(v->b.x, v->b.y), flags);
            else
                CGContextDrawRadialGradient(c, gradient, a, 0, a, v->radius, flags);
            CGGradientRelease(gradient);
        } else
            status = 1;
    }
    CGContextRestoreGState(c);
    return status;
}
#endif

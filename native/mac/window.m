#include "../window.h"
#include "graphics.h"
#include "raster.h"
#import <QuartzCore/QuartzCore.h>
#include <malloc/malloc.h>

// UI-thread only. A generation rejects queued work from a finished event loop.
static NSMutableArray<NSWindow *> *windows;
static const WuiHost *factory;
static uint64_t nextId, generation;
static unsigned pendingOpens;
static BOOL stopping;
static NSWindow *openWindow(void);
static void releaseInactiveSurfaces(void);
static void reclaim(void) {
    releaseInactiveSurfaces();
    clearGeometry();
    trimTextCache();
    malloc_zone_pressure_relief(NULL, 0);
}

static unsigned modifiers(NSEvent *e) {
    NSEventModifierFlags f = e.modifierFlags;
    return !!(f & NSEventModifierFlagShift) | (!!(f & NSEventModifierFlagControl) << 1) |
           (!!(f & NSEventModifierFlagOption) << 2) | (!!(f & NSEventModifierFlagCommand) << 3);
}
static unsigned keyCode(unsigned key) {
    switch (key) {
    case 123:
        return WUI_LEFT;
    case 124:
        return WUI_RIGHT;
    case 126:
        return WUI_TOP;
    case 125:
        return WUI_BOTTOM;
    case 115:
        return WUI_HOME;
    case 119:
        return WUI_END;
    case 116:
        return WUI_PREV;
    case 121:
        return WUI_NEXT;
    case 36:
    case 76:
        return WUI_RETURN;
    case 53:
        return WUI_ESC;
    case 51:
        return WUI_BACKSPACE;
    case 117:
        return WUI_DELETE;
    case 48:
        return WUI_TAB;
    case 49:
        return WUI_SPACE;
    default:
        return key + 256;
    }
}
#ifdef WUI_VECTOR
#include "planes.h"
#endif
static void emit(void *ctx, Draw *d) {
    Canvas *v = ctx;
    CGContextRef c = v->ctx;
#ifdef WUI_VECTOR
    if (v->planes && !c && (d->op == 1 || d->op == 10)) {
        planeFill(v, d);
        return;
    }
    if (!c && d->op != 7 && d->op != 11 && d->op != 6)
        return;
#endif
    if (d->op == 9) {
        CGContextSaveGState(c);
        CGContextSetRGBStrokeColor(c, ((d->color >> 16) & 255) / 255.,
                                   ((d->color >> 8) & 255) / 255., (d->color & 255) / 255., 1.);
        CGContextSetLineWidth(c, d->size);
        CGContextSetLineCap(c, kCGLineCapRound);
        CGContextMoveToPoint(c, d->x, d->y);
        CGContextAddLineToPoint(c, d->w, d->h);
        CGContextStrokePath(c);
        CGContextRestoreGState(c);
    } else if (d->op == 10) {
        CGContextSaveGState(c);
        CGContextSetAlpha(c, d->size);
        fill(c, CGRectMake(d->x, d->y, d->w, d->h), d->color, 0.);
        CGContextRestoreGState(c);
    } else if (d->op == 11) {
        Canvas measure = {0};
        d->op = 2;
        raster(&measure, d, nil);
    } else if (d->op == 7)
        widthOf(d);
    else
        raster(ctx, d, nil);
}

#ifdef WUI_TEST
static unsigned frameCount;
#endif
static void copyClientText(void *ctx, const char *bytes, size_t len) {
    [(__bridge NSMutableData *)ctx appendBytes:bytes length:len];
}
@interface WUIContent : NSView <NSTextInputClient, NSWindowDelegate> {
  @public
    WuiHost binding;
#ifdef WUI_VECTOR
    WUIPlanes *planes;
    BOOL layerPending;
#endif
    uint64_t serial, frameID;
    const WuiHost *host;
    WuiRect caret;
    CALayer *strip, *rail, *footer;
    NSRect scrollBounds, contentBounds;
    CGFloat stripScale;
    unsigned rollsThisTurn;
    CALayer *patch;
    NSRect patchBounds;
    CGFloat patchScale;
    CGContextRef paintBuffer;
    BOOL presented, fragmented;
    NSTrackingArea *tracking;
    NSString *marked;
    NSRange selection;
    BOOL closing;
#ifdef WUI_MOTION
    CADisplayLink *clockLink;
    NSTimer *clockTimer;
    BOOL clockSuspended, coarse;
#ifdef WUI_MOTION_PROBE
    unsigned ticksDelivered;
#endif
#endif
}
@end
@implementation WUIContent
#ifdef WUI_MOTION
#include "motion.inc"
#endif
#ifdef WUI_VECTOR
- (BOOL)wantsUpdateLayer {
    return NO;
}
- (void)updateLayer {
    if (!host || closing || !planes || (!layerPending && frameID))
        return;
    layerPending = NO;
    if (patch)
        [self discardPatch];
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    [planes begin:self];
    Canvas c = {
        NULL, self.window.isKeyWindow, -CGFLOAT_MAX, CGFLOAT_MAX, self.window.backingScaleFactor,
        NULL, (__bridge void *)planes, planeCommand};
    beginTextFrame();
    NSSize size = self.bounds.size;
    host->draw(host->state, &c, emit, size.width, size.height, c.scale, &caret,
               (WuiRect){0, 0, size.width, size.height}, ++frameID, WUI_VECTOR_FN);
    finishTextFrame();
    [planes finish];
    presented = YES;
    // A dense or high-DPI scene may exceed the visible plane budget. Replay
    // this same logical frame into one surface rather than losing content.
    if (planes->overflow) {
        [planes reset];
        size_t w = ceil(size.width * c.scale), h = ceil(size.height * c.scale);
        CGContextRef fallback =
            CGBitmapContextCreate(NULL, w, h, 8, 0, planes->colors,
                                  kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
        if (fallback) {
            CGContextTranslateCTM(fallback, 0, h);
            CGContextScaleCTM(fallback, c.scale, -c.scale);
            [self paint:self.bounds ctx:fallback];
            CGImageRef image = CGBitmapContextCreateImage(fallback);
            self.layer.contentsScale = c.scale;
            self.layer.contents = (__bridge id)image;
            if (image)
                CGImageRelease(image);
            CGContextRelease(fallback);
        }
    } else if (self.layer.contents)
        self.layer.contents = nil;
#ifdef WUI_TEST
    if (frameID % 100 == 1)
        printf("LAYERS,%llu,%lu,%lu\n", (unsigned long long)frameID, (unsigned long)planes->cursor,
               (unsigned long)planes->used);
#endif
    [CATransaction commit];
#ifdef WUI_TEST
    frameCount++;
#endif
}
#endif
- (CALayer *)makeBackingLayer {
    if (self.wantsUpdateLayer)
        return [super makeBackingLayer];
    CALayer *l = [CALayer layer];
    l.contentsFormat = kCAContentsFormatRGBA8Uint;
    return l;
}
- (BOOL)isOpaque {
    return YES;
}
- (BOOL)isFlipped {
    return YES;
}
- (BOOL)acceptsFirstResponder {
    return YES;
}
- (void)discardPatch {
    [patch removeFromSuperlayer];
    patch = nil;
    if (paintBuffer)
        CGContextRelease(paintBuffer);
    paintBuffer = NULL;
}
- (void)dealloc {
    if (paintBuffer)
        CGContextRelease(paintBuffer);
}
- (void)drawRect:(NSRect)dirty {
    if (!host || closing)
        return;
    if (strip && NSIntersectsRect(scrollBounds, dirty)) {
        if (!NSContainsRect(dirty, scrollBounds))
            [self setNeedsDisplay:YES];
        [self dropScroll];
    }
    if (patch && NSIntersectsRect(patchBounds, dirty)) {
        if (!NSContainsRect(dirty, patchBounds))
            [self setNeedsDisplay:YES];
        [self discardPatch];
    }
    frameID++;
    CGContextRef ctx = NSGraphicsContext.currentContext.CGContext;
    const NSRect *rects = NULL;
    NSInteger count = 0;
    if (fragmented) {
        [self getRectsBeingDrawn:&rects count:&count];
        fragmented = NO;
    }
    if (count > 1 && count <= 16) {
        beginTextFrame();
        for (NSInteger i = 0; i < count; i++) {
            CGContextSaveGState(ctx);
            CGContextClipToRect(ctx, rects[i]);
            [self paint:rects[i] ctx:ctx];
            CGContextRestoreGState(ctx);
        }
        finishTextFrame();
    } else
        [self paint:dirty ctx:ctx];
    presented = YES;
#ifdef WUI_TEST
    frameCount++;
#endif
}
- (void)paint:(NSRect)dirty ctx:(CGContextRef)ctx {
    NSSize size = self.bounds.size;
    Canvas c = {.ctx = ctx,
                .focused = self.window.isKeyWindow,
                .maxY = size.height,
                .scale = self.window.backingScaleFactor};
#ifdef WUI_VECTOR
    c.minY = -CGFLOAT_MAX;
    c.maxY = CGFLOAT_MAX;
#endif
    // Opaque content owns the full dirty region, including any unpainted space.
    fill(c.ctx, dirty, 0xffffff, 0);
    BOOL outer = !recording;
    if (outer)
        beginTextFrame();
    host->draw(host->state, &c, emit, size.width, size.height, c.scale, &caret,
               (WuiRect){dirty.origin.x, dirty.origin.y, dirty.size.width, dirty.size.height},
               frameID, WUI_VECTOR_FN);
    if (outer)
        finishTextFrame();
#ifdef WUI_TRACE
    size_t bitmapBytes = paintBuffer ? CGBitmapContextGetBytesPerRow(paintBuffer) *
                                           CGBitmapContextGetHeight(paintBuffer)
                                     : 0;
    for (CALayer *s in strip.sublayers)
        if (s.contents) {
            CGImageRef i = (__bridge CGImageRef)s.contents;
            bitmapBytes += CGImageGetHeight(i) * CGImageGetBytesPerRow(i);
        }
    fprintf(stderr, "SURFACE,%llu,%llu,%u,%zu,%zu,%.2f\n", (unsigned long long)serial,
            (unsigned long long)frameID, committed->count, committed->cost, bitmapBytes, c.scale);
#endif
}
#include "scroll.inc"
// Repeated edits in one small rect avoid copying the full backing store.
// CGBitmapContextCreateImage gives CA a stable copy-on-write snapshot.
- (BOOL)updatePatch:(NSRect)rect {
    CGFloat scale = self.window.backingScaleFactor;
    BOOL pending = self.needsDisplay;
#ifdef WUI_VECTOR
    if (planes)
        pending = layerPending;
#endif
    if (!presented || pending || !self.layer || scale <= 0 || !NSContainsRect(self.bounds, rect))
        return NO;
    rect = NSIntegralRect(rect);
    size_t width = ceil(rect.size.width * scale), height = ceil(rect.size.height * scale);
    // A moving curve can reuse a slightly larger patch across successive
    // pointer positions. Fallback unions the old footprint on leaving it.
#ifdef WUI_VECTOR
    const size_t budget = 160 * 1024;
    if (patch && NSContainsRect(patchBounds, rect) && patchScale == scale)
        rect = patchBounds;
#ifndef WUI_MOTION
    else if (!strip && !planes && !patch && width * height >= 16384) {
        NSRect bigger = NSIntersectionRect(self.bounds, NSInsetRect(rect, -20, -20));
        if (bigger.size.width * bigger.size.height * scale * scale <= budget)
            rect = bigger;
    }
#endif
    width = ceil(rect.size.width * scale);
    height = ceil(rect.size.height * scale);
#else
    const size_t budget = 40960;
#endif
    if (strip && NSIntersectsRect(rect, scrollBounds))
        return NO;
    if (!width || !height || width > 32768 || height > 32768 || width * height > budget)
        return NO;
    if (patch && (patchScale != scale || !NSEqualRects(rect, patchBounds)))
        return NO;
    if (!patch) {
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        paintBuffer =
            CGBitmapContextCreate(NULL, width, height, 8, 0, space,
                                  kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
        CGColorSpaceRelease(space);
        if (!paintBuffer)
            return NO;
        patchBounds = rect;
        patchScale = scale;
        patch = [CALayer layer];
        patch.opaque = YES;
        patch.contentsScale = scale;
        patch.frame = [self convertRectToLayer:rect];
        [self.layer addSublayer:patch];
    }
    CGContextSaveGState(paintBuffer);
    CGContextTranslateCTM(paintBuffer, -rect.origin.x * scale, NSMaxY(rect) * scale);
    CGContextScaleCTM(paintBuffer, scale, -scale);
    frameID++;
    [self paint:rect ctx:paintBuffer];
#ifdef WUI_TEST
    if (frameID % 20 == 0)
        printf("PATCH,%llu,%.1f,%.1f\n", (unsigned long long)frameID, rect.size.width,
               rect.size.height);
#endif
    CGContextRestoreGState(paintBuffer);
    CGImageRef image = CGBitmapContextCreateImage(paintBuffer);
    if (!image) {
        [self discardPatch];
        return NO;
    }
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    patch.contents = (__bridge id)image;
    [CATransaction commit];
    CGImageRelease(image);
#ifdef WUI_TEST
    frameCount++;
#endif
    return YES;
}
- (void)invalidateRegion:(WuiRect)region {
#ifdef WUI_VECTOR
    if (planes) {
        if (region.w > 0 && region.h > 0 && region.w * region.h <= 20000 && !layerPending &&
            [self updatePatch:NSMakeRect(region.x, region.y, region.w, region.h)])
            return;
        layerPending = YES;
        [self setNeedsDisplay:YES];
        return;
    }
#endif
    NSRect rect = NSMakeRect(region.x, region.y, region.w, region.h);
    if (region.w > 0 && region.h > 0 && host && [self roll:host->scroll(host->state) within:rect])
        return;
    if (strip && (NSIsEmptyRect(rect) || NSIntersectsRect(scrollBounds, rect))) {
        if (region.w > 0 && region.h > 0)
            rect = NSUnionRect(rect, scrollBounds);
        [self dropScroll];
        if (!region.w || !region.h)
            [self setNeedsDisplay:YES];
        else
            [self setNeedsDisplayInRect:rect];
        return;
    }
    if (region.w > 0 && region.h > 0 && [self updatePatch:rect])
        return;
    if (patch) {
        if (region.w > 0 && region.h > 0)
            rect = NSUnionRect(rect, patchBounds);
        [self discardPatch];
    }
    if (region.w > 0 && region.h > 0)
        [self setNeedsDisplayInRect:rect];
    else
        [self setNeedsDisplay:YES];
}
- (void)send:(int)kind
        code:(unsigned)code
       flags:(unsigned)flags
          at:(NSPoint)p
       delta:(NSPoint)d
       value:(NSString *)value {
    if (!host || closing)
        return;
    NSData *bytes = [value dataUsingEncoding:NSUTF8StringEncoding];
    int response =
        host->event(host->state, kind, code, flags, p.x, p.y, d.x, d.y, bytes.bytes, bytes.length);
    [self applyResponse:response];
}
- (void)applyResponse:(int)response {
#ifdef WUI_MOTION
    BOOL slow = (response & WUI_COARSE) != 0;
    if (slow != coarse) {
        [self stopClock];
        coarse = slow;
    }
    response &= ~WUI_COARSE;
    [self scheduleClock:(response & WUI_ACTIVE) != 0];
    response &= ~WUI_ACTIVE;
#endif
    if (response == WUI_REDRAW) {
        WuiRect pieces[8];
        size_t count = host->regions(host->state, pieces, 8);
#ifdef WUI_VECTOR
        if (planes)
            count = 0;
#endif
        if (count) {
            // A transient patch or scrolling strip is newer than the backing store.
            if (patch) {
                [self setNeedsDisplayInRect:patchBounds];
                [self discardPatch];
            }
            if (strip) {
                [self setNeedsDisplayInRect:scrollBounds];
                [self dropScroll];
            }
            fragmented = YES;
            for (size_t i = 0; i < count; i++) {
                WuiRect r = pieces[i];
                [self setNeedsDisplayInRect:NSMakeRect(r.x, r.y, r.w, r.h)];
            }
        } else
            [self invalidateRegion:host->damage(host->state)];
    }
    if (response == WUI_QUIT)
        [self.window performSelector:@selector(performClose:) withObject:nil afterDelay:0];
}
- (void)resize {
#ifdef WUI_VECTOR
    layerPending = YES;
#endif
    NSSize size = self.bounds.size;
    [self send:WUI_RESIZE
          code:0
         flags:0
            at:NSMakePoint(size.width, size.height)
         delta:NSMakePoint(self.window.backingScaleFactor, 0)
         value:nil];
    [self setNeedsDisplay:YES];
}
- (void)windowDidResize:(NSNotification *)n {
    [self resize];
}
- (void)screenChanged {
    [self dropScroll];
    [self discardPatch];
#ifdef WUI_VECTOR
    [planes reset];
#endif
    [self resize];
    if (marked.length) [self.inputContext invalidateCharacterCoordinates];
}
- (void)windowDidChangeScreen:(NSNotification *)n {
    [self screenChanged];
}
- (void)windowDidMove:(NSNotification *)n {
    if (marked.length) [self.inputContext invalidateCharacterCoordinates];
}
- (void)windowDidChangeBackingProperties:(NSNotification *)n {
    [self screenChanged];
}
- (void)windowDidMiniaturize:(NSNotification *)n {
#ifdef WUI_MOTION
    [self suspendClock];
#endif
    [self invalidateRegion:(WuiRect){0}];
    reclaim();
}
- (void)windowDidBecomeKey:(NSNotification *)n {
    [self send:WUI_FOCUS code:1 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
}
- (void)windowDidResignKey:(NSNotification *)n {
    [self unmarkText];
    [self send:WUI_CANCEL code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
    [self send:WUI_FOCUS code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
}
- (void)windowWillClose:(NSNotification *)n {
    closing = YES;
#ifdef WUI_MOTION
    [self stopClock];
#endif
    [self dropScroll];
    [self discardPatch];
    if (host)
        host->event(host->state, WUI_CLOSE, 0, 0, 0, 0, 0, 0, NULL, 0);
    const WuiHost *old = host;
    host = NULL;
    if (old)
        old->destroy(old->state);
    [windows removeObjectIdenticalTo:n.object];
    self.window.delegate = nil;
    if (windows.count) {
        trimTextCache();
        return;
    }
    stopping = YES;
    [NSApp stop:nil];
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                        location:NSZeroPoint
                                   modifierFlags:0
                                       timestamp:0
                                    windowNumber:0
                                         context:nil
                                         subtype:0
                                           data1:0
                                           data2:0]
             atStart:YES];
}
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (tracking)
        [self removeTrackingArea:tracking];
    tracking = [[NSTrackingArea alloc]
        initWithRect:NSZeroRect
             options:NSTrackingMouseMoved | NSTrackingMouseEnteredAndExited |
                     NSTrackingActiveInKeyWindow | NSTrackingInVisibleRect
               owner:self
            userInfo:nil];
    [self addTrackingArea:tracking];
}
- (void)pointer:(NSEvent *)e kind:(int)kind {
    NSPoint p = [self convertPoint:e.locationInWindow fromView:nil];
    NSPoint d = NSZeroPoint;
    if (kind == WUI_SCROLL) {
        CGFloat factor = e.hasPreciseScrollingDeltas ? 1 : 25;
        d = NSMakePoint(-e.scrollingDeltaX * factor, -e.scrollingDeltaY * factor);
    }
    [self send:kind code:0 flags:modifiers(e) at:p delta:d value:nil];
}
- (void)mouseDown:(NSEvent *)e {
    [self unmarkText];
    [self pointer:e kind:WUI_DOWN];
    if (self.needsDisplay) [self displayIfNeeded];
}
- (void)mouseDragged:(NSEvent *)e {
    [self pointer:e kind:WUI_DRAG];
}
- (void)mouseUp:(NSEvent *)e {
    [self pointer:e kind:WUI_UP];
    if (self.needsDisplay) [self displayIfNeeded];
}
- (void)mouseMoved:(NSEvent *)e {
    [self pointer:e kind:WUI_MOVE];
}
- (void)mouseExited:(NSEvent *)e {
    [self pointer:e kind:WUI_LEAVE];
}
- (void)magnifyWithEvent:(NSEvent *)e {
    NSPoint at = [self convertPoint:e.locationInWindow fromView:nil];
    [self send:WUI_MAGNIFY
          code:0
         flags:modifiers(e)
            at:at
         delta:NSMakePoint(MAX(0.01, 1. + e.magnification), 0)
         value:nil];
}
- (void)scrollWheel:(NSEvent *)e {
    [self pointer:e kind:WUI_SCROLL];
}
- (void)keyDown:(NSEvent *)e {
    if ([self windowShortcut:e])
        return;
    if (!self.hasMarkedText)
        [self send:WUI_KEY_DOWN
              code:keyCode(e.keyCode)
             flags:modifiers(e)
                at:NSZeroPoint
             delta:NSZeroPoint
             value:nil];
    if (!(e.modifierFlags & NSEventModifierFlagCommand))
        [self interpretKeyEvents:@[ e ]];
}
- (void)keyUp:(NSEvent *)e {
    [self send:WUI_KEY_UP
          code:keyCode(e.keyCode)
         flags:modifiers(e)
            at:NSZeroPoint
         delta:NSZeroPoint
         value:nil];
}
- (BOOL)windowShortcut:(NSEvent *)e {
    if (!(e.modifierFlags & NSEventModifierFlagCommand) || !host || closing)
        return NO;
    NSString *k = e.charactersIgnoringModifiers.lowercaseString;
    if ([k isEqualToString:@"n"] && host->max_windows > 1) {
        if (!e.isARepeat && !wui_post(WUI_NEW, 0))
            NSBeep();
    } else if ([k isEqualToString:@"w"]) {
        wui_post(WUI_REMOVE, serial);
    } else if ([k isEqualToString:@"q"]) {
        for (NSWindow *w in windows)
            wui_post(WUI_REMOVE, ((WUIContent *)w.contentView)->serial);
    } else if ([k isEqualToString:@"]"] || [k isEqualToString:@"["]) {
        NSUInteger index = [windows indexOfObjectIdenticalTo:self.window];
        if (index == NSNotFound)
            return NO;
        NSUInteger target =
            (index + ([k isEqualToString:@"]"] ? 1 : windows.count - 1)) % windows.count;
        wui_post(WUI_ACTIVATE, ((WUIContent *)windows[target].contentView)->serial);
    } else
        return NO;
    return YES;
}
- (BOOL)performKeyEquivalent:(NSEvent *)e {
    return [self windowShortcut:e] || [super performKeyEquivalent:e];
}
- (void)doCommandBySelector:(SEL)selector {
}
#include "text.inc"
@end

#ifdef WUI_VECTOR
@interface WUIRetainedContent : WUIContent
@end
@implementation WUIRetainedContent
- (BOOL)wantsUpdateLayer {
    return YES;
}
@end
#endif
static void releaseInactiveSurfaces(void) {
    for (NSWindow *w in windows) {
        WUIContent *v = (WUIContent *)w.contentView;
#ifdef WUI_VECTOR
        if(v->host)v->host->event(v->host->state,WUI_PRESSURE,0,0,0,0,0,0,NULL,0);
        if (v->planes) {
            [v->planes reset];
            v->layerPending = YES;
            [v setNeedsDisplay:YES];
        }
#endif
        if (v->strip || v->patch)
            [v invalidateRegion:(WuiRect){0}];
    }
}
static NSWindow *openWindow(void) {
    const WuiHost *h = factory;
    if (!h || stopping || windows.count >= h->max_windows)
        return nil;
    NSRect r = NSMakeRect(0, 0, h->width, h->height);
    NSWindow *w = [[NSWindow alloc]
        initWithContentRect:r
                  styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
                            NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable
                    backing:NSBackingStoreBuffered
                      defer:NO];
    if (!w)
        return nil;
    w.releasedWhenClosed = NO;
    w.animationBehavior = NSWindowAnimationBehaviorNone;
    w.tabbingMode = NSWindowTabbingModeDisallowed;
    w.titlebarAppearsTransparent = YES;
    w.opaque = YES;
    w.backgroundColor = NSColor.whiteColor;
    w.colorSpace = NSColorSpace.sRGBColorSpace;
    w.title = [NSString stringWithUTF8String:h->title];
    w.contentMinSize = NSMakeSize(h->min_width, h->min_height);
    uint64_t serial = ++nextId;
    void *state = h->create(h->state, serial);
    Class type = WUIContent.class;
#ifdef WUI_VECTOR
    if (h->retained(state))
        type = WUIRetainedContent.class;
#endif
    WUIContent *view = [[type alloc] initWithFrame:r];
    view->serial = serial;
    view->binding = *h;
    view->binding.state = state;
    view->host = &view->binding;
#ifdef WUI_VECTOR
    if (type == WUIRetainedContent.class)
        view->planes = [WUIPlanes new];
#endif
    if (view->serial > 1)
        w.title = [w.title stringByAppendingFormat:@" · %llu", (unsigned long long)view->serial];
    [windows addObject:w];
#ifdef WUI_AX
    h->attach(state, (__bridge void *)view, serial);
#endif
    w.contentView = view;
    view.wantsLayer = YES;
    view.layerContentsRedrawPolicy = NSViewLayerContentsRedrawOnSetNeedsDisplay;
    view.layer.opaque = YES;
    view.layer.drawsAsynchronously = NO;
    w.delegate = view;
    w.acceptsMouseMovedEvents = YES;

    if (windows.count == 1)
        [w center];
    else {
        NSWindow *parent = windows[windows.count - 2];
        NSRect r0 = parent.frame;
        [w cascadeTopLeftFromPoint:NSMakePoint(r0.origin.x + 22., NSMaxY(r0) - 22.)];
    }
    [w makeFirstResponder:view];
    [view resize];
#ifdef WUI_TEST
    if (view->serial == 1) {
        extern void wui_test(NSWindow *, WUIContent *);
        wui_test(w, view);
    } else
        [w orderFront:nil];
#else
    [w makeKeyAndOrderFront:nil];
#endif
    return w;
}
static NSWindow *findWindow(uint64_t sid) {
    for (NSWindow *w in windows)
        if (((WUIContent *)w.contentView)->serial == sid)
            return w;
    return nil;
}
int wui_post(int cmd, uint64_t sid) {
    if (!NSThread.isMainThread || !factory || stopping)
        return 0;
    if (cmd == WUI_NEW) {
        if (factory->max_windows < 2 || windows.count + pendingOpens >= factory->max_windows)
            return 0;
        pendingOpens++;
    } else if (cmd != WUI_TRIM && !findWindow(sid))
        return 0;
    uint64_t ticket = generation;
    dispatch_async(dispatch_get_main_queue(), ^{
      if (ticket != generation || !factory || stopping)
          return;
      NSWindow *w = findWindow(sid);
      switch (cmd) {
      case WUI_NEW:
          pendingOpens--;
          openWindow();
          break;
      case WUI_ACTIVATE:
          if (w.isMiniaturized)
              [w deminiaturize:nil];
          [w makeKeyAndOrderFront:nil];
          break;
      case WUI_REMOVE:
          [w performClose:nil];
          break;
#ifdef WUI_STUDIO
      case WUI_PICK: {
          if (!w)
              break;
          NSOpenPanel *panel = [NSOpenPanel openPanel];
          panel.allowsMultipleSelection = NO;
          panel.canChooseDirectories = NO;
          [panel beginSheetModalForWindow:w
                        completionHandler:^(NSModalResponse result) {
                          if (result != NSModalResponseOK || !factory || generation != ticket)
                              return;
                          NSWindow *target = findWindow(sid);
                          WUIContent *content = (WUIContent *)target.contentView;
                          if (content && panel.URL.isFileURL)
                              [content send:WUI_FILE
                                       code:0
                                      flags:0
                                         at:NSZeroPoint
                                      delta:NSZeroPoint
                                      value:panel.URL.path];
                        }];
          break;
      }
#endif
      case WUI_ACCESS:
          if (w) [(WUIContent *)w.contentView send:WUI_ACCESS code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
          break;
      case WUI_REFRESH:
          if (w)
              [(WUIContent *)w.contentView invalidateRegion:(WuiRect){0}];
          break;
      case WUI_TRIM:
          reclaim();
          break;
      }
    });
    return 1;
}
#ifdef WUI_STUDIO
uint64_t wui_loop_token(void) { return NSThread.isMainThread ? generation : 0; }
void wui_notify(uint64_t token, uint64_t sid) {
    dispatch_async(dispatch_get_main_queue(), ^{
      if (token && token == generation && factory && !stopping)
          wui_post(WUI_REFRESH, sid);
    });
}
#endif
int wui_run(const WuiHost *h) {
    if (h->abi != WUI_HOST_ABI || h->host_size != sizeof(WuiHost))
        return 5;
    @autoreleasepool {
        if (!NSThread.isMainThread || factory || NSApp.isRunning)
            return 1;
        NSApplication *app = NSApplication.sharedApplication;
#ifdef WUI_TEST
#ifdef WUI_MOTION_PROBE
        if (getenv("WUI_THREE") || getenv("WUI_FOREGROUND"))
            [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        else
#endif
            [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
#else
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
#endif
        nextId = 0;
        generation++;
        stopping = NO;
        pendingOpens = 0;
        windows = [NSMutableArray array];
        factory = h;
        textBudget = h->cache_bytes / 2;
        NSWindow *first = openWindow();
        if (!first) {
            factory = NULL;
            windows = nil;
            return 2;
        }
        dispatch_source_t pressure =
            dispatch_source_create(DISPATCH_SOURCE_TYPE_MEMORYPRESSURE, 0,
                                   DISPATCH_MEMORYPRESSURE_WARN | DISPATCH_MEMORYPRESSURE_CRITICAL,
                                   dispatch_get_main_queue());
        if (pressure) {
            dispatch_source_set_event_handler(pressure, ^{
              reclaim();
            });
            dispatch_resume(pressure);
        }
#ifndef WUI_TEST
        [app activateIgnoringOtherApps:YES];
#endif
        [app run];
        stopping = YES;
        if (pressure)
            dispatch_source_cancel(pressure);
        for (NSWindow *w in windows.copy)
            [w close];
        windows = nil;
        clearGeometry();
        factory = NULL;
        trimTextCache();
    }
    return 0;
}
#ifdef WUI_TEST
#ifdef WUI_SOAK
#include "../../tools/soak-probe.m"
#elif defined(WUI_PLATFORM)
#include "../../tools/platform-probe.m"
#elif defined(WUI_MOTION_PROBE)
#include "../../tools/motion-probe.m"
#elif defined(WUI_STUDIO_TEST)
#include "../../tools/studio-probe.m"
#elif defined(WUI_CANVAS)
#include "../../tools/canvas-probe.m"
#elif defined(WUI_MULTI)
#include "../../tools/windows-probe.m"
#elif defined(WUI_PACED)
#include "../../tools/paced-probe.m"
#elif defined(WUI_DESK)
#include "../../tools/desk-probe.m"
#else
#include "../../tools/mac-probe.m"
#endif
#endif

int wui_copy_text(const uint8_t *bytes, size_t len) {
    @autoreleasepool {
        NSString *s = [[NSString alloc] initWithBytes:bytes
                                               length:len
                                             encoding:NSUTF8StringEncoding];
        if (!s)
            return 0;
        NSPasteboard *pb = NSPasteboard.generalPasteboard;
        [pb clearContents];
        return [pb setString:s forType:NSPasteboardTypeString];
    }
}
void wui_paste_text(void *ctx, void (*receive)(void *, const uint8_t *, size_t)) {
    @autoreleasepool {
        NSString *s = [NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
        NSData *data = [s dataUsingEncoding:NSUTF8StringEncoding];
        if (data.length)
            receive(ctx, data.bytes, data.length);
    }
}

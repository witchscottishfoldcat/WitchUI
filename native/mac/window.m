#include "../window.h"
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
static void emit(void *ctx, Draw *d) {
    Canvas *v = ctx;
    CGContextRef c = v->ctx;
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
@interface WUIContent : NSView <NSTextInputClient, NSWindowDelegate> {
  @public
    WuiHost binding;
    uint64_t serial;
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
    BOOL presented;
    NSTrackingArea *tracking;
    NSString *marked;
    NSRange selection;
    BOOL closing;
}
@end
@implementation WUIContent
- (CALayer *)makeBackingLayer {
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
    [self paint:dirty ctx:NSGraphicsContext.currentContext.CGContext];
    presented = YES;
#ifdef WUI_TEST
    frameCount++;
#endif
}
- (void)paint:(NSRect)dirty ctx:(CGContextRef)ctx {
    NSSize size = self.bounds.size;
    Canvas c = {ctx, self.window.isKeyWindow, 0, size.height, self.window.backingScaleFactor, NULL};
    // Opaque content owns the full dirty region, including any unpainted space.
    fill(c.ctx, dirty, 0xffffff, 0);
    BOOL outer = !recording;
    if (outer)
        beginTextFrame();
    host->draw(host->state, &c, emit, size.width, size.height, c.scale, &caret,
               (WuiRect){dirty.origin.x, dirty.origin.y, dirty.size.width, dirty.size.height});
    if (outer)
        finishTextFrame();
}
#include "scroll.inc"
// Repeated edits in one small rect avoid copying the full backing store.
// CGBitmapContextCreateImage gives CA a stable copy-on-write snapshot.
- (BOOL)updatePatch:(NSRect)rect {
    CGFloat scale = self.window.backingScaleFactor;
    if (!presented || self.needsDisplay || !self.layer || scale <= 0 ||
        !NSContainsRect(self.bounds, rect))
        return NO;
    rect = NSIntegralRect(rect);
    size_t width = ceil(rect.size.width * scale), height = ceil(rect.size.height * scale);
    if (!width || !height || width > 32768 || height > 32768 || width * height > 40960)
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
    [self paint:rect ctx:paintBuffer];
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
    NSRect rect = NSMakeRect(region.x, region.y, region.w, region.h);
    if (region.w > 0 && region.h > 0 && host && [self roll:host->scroll(host->state) within:rect])
        return;
    if (strip) {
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
    if (response == WUI_REDRAW) {
        [self invalidateRegion:host->damage(host->state)];
    }
    if (response == WUI_QUIT)
        [self.window performSelector:@selector(performClose:) withObject:nil afterDelay:0];
}
- (void)resize {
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
- (void)windowDidChangeBackingProperties:(NSNotification *)n {
    [self resize];
}
- (void)windowDidMiniaturize:(NSNotification *)n {
    [self invalidateRegion:(WuiRect){0}];
    reclaim();
}
- (void)windowDidBecomeKey:(NSNotification *)n {
    [self send:WUI_FOCUS code:1 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
}
- (void)windowDidResignKey:(NSNotification *)n {
    [self send:WUI_CANCEL code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
    [self send:WUI_FOCUS code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
}
- (void)windowWillClose:(NSNotification *)n {
    closing = YES;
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
    [self pointer:e kind:WUI_DOWN];
}
- (void)mouseDragged:(NSEvent *)e {
    [self pointer:e kind:WUI_DRAG];
}
- (void)mouseUp:(NSEvent *)e {
    [self pointer:e kind:WUI_UP];
}
- (void)mouseMoved:(NSEvent *)e {
    [self pointer:e kind:WUI_MOVE];
}
- (void)mouseExited:(NSEvent *)e {
    [self pointer:e kind:WUI_LEAVE];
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
- (void)insertText:(id)value replacementRange:(NSRange)r {
    marked = nil;
    selection = NSMakeRange(0, 0);
    [self send:WUI_TEXT
          code:0
         flags:0
            at:NSZeroPoint
         delta:NSZeroPoint
         value:[value isKindOfClass:NSString.class] ? value : [value string]];
}
- (void)setMarkedText:(id)value selectedRange:(NSRange)sel replacementRange:(NSRange)r {
    marked = [value isKindOfClass:NSString.class] ? value : [value string];
    selection = sel;
    [self send:WUI_COMPOSE code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:marked];
}
- (void)unmarkText {
    if (marked.length)
        [self insertText:marked replacementRange:NSMakeRange(NSNotFound, 0)];
}
- (BOOL)hasMarkedText {
    return marked.length > 0;
}
- (NSRange)markedRange {
    return NSMakeRange(marked.length ? 0 : NSNotFound, marked.length);
}
- (NSRange)selectedRange {
    return selection;
}
- (NSArray *)validAttributesForMarkedText {
    return @[];
}
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)r
                                                actualRange:(NSRangePointer)a {
    return nil;
}
- (NSUInteger)characterIndexForPoint:(NSPoint)p {
    return NSNotFound;
}
- (NSRect)firstRectForCharacterRange:(NSRange)r actualRange:(NSRangePointer)a {
    if (a)
        *a = r;
    NSRect box = NSMakeRect(caret.x, caret.y, MAX(1, caret.w), MAX(1, caret.h));
    return [self.window convertRectToScreen:[self convertRect:box toView:nil]];
}
@end

static void releaseInactiveSurfaces(void) {
    for (NSWindow *w in windows) {
        WUIContent *v = (WUIContent *)w.contentView;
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
    WUIContent *view = [[WUIContent alloc] initWithFrame:r];
    view->serial = ++nextId;
    view->binding = *h;
    view->binding.state = h->create(h->state, view->serial);
    view->host = &view->binding;
    if (view->serial > 1)
        w.title = [w.title stringByAppendingFormat:@" · %llu", (unsigned long long)view->serial];
    [windows addObject:w];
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
      case WUI_REFRESH:
          [w.contentView setNeedsDisplay:YES];
          break;
      case WUI_TRIM:
          reclaim();
          break;
      }
    });
    return 1;
}
int wui_run(const WuiHost *h) {
    @autoreleasepool {
        if (!NSThread.isMainThread || factory || NSApp.isRunning)
            return 1;
        NSApplication *app = NSApplication.sharedApplication;
#ifdef WUI_TEST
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
        factory = NULL;
        trimTextCache();
    }
    return 0;
}
#ifdef WUI_TEST
#ifdef WUI_MULTI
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

// One persistent entry per visible plane in painter's order. No borrowed
// application pointers or drawing contexts survive the frame.
@interface WUIPlane : CALayer
@property(nonatomic) uint64_t stamp;
@property(nonatomic) NSUInteger kind;
@property(nonatomic) NSUInteger bytes;
@end
@implementation WUIPlane
@end

@interface WUIPlanes : NSObject {
  @public
    __weak NSView *owner;
    NSMutableArray<WUIPlane *> *list;
    NSUInteger cursor, used;
    BOOL overflow;
    WUIPlane *active;
    CGColorSpaceRef colors;
}
- (void)begin:(NSView *)view;
- (void)finish;
- (void)reset;
- (WUIPlane *)acquire:(NSUInteger)type;
@end
@implementation WUIPlanes
- (instancetype)init {
    if ((self = [super init])) {
        list = [NSMutableArray new];
        colors = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    }
    return self;
}
- (void)dealloc {
    if (colors)
        CGColorSpaceRelease(colors);
}
- (void)begin:(NSView *)view {
    owner = view;
    cursor = 0;
    used = 0;
    overflow = NO;
}
- (WUIPlane *)acquire:(NSUInteger)type {
    WUIPlane *item;
    if (cursor == list.count) {
        item = [WUIPlane layer];
        [owner.layer addSublayer:item];
        [list addObject:item];
    } else
        item = list[cursor];
    cursor++;
    if (item.kind != type) {
        item.kind = type;
        item.contentsRect = CGRectMake(0,0,1,1);
        item.backgroundColor = nil;
        item.cornerRadius = 0;
        item.sublayers = nil;
        item.contents = nil;
        item.stamp = 0;
        item.bytes = 0;
        item.opacity = 1;
    }
    return item;
}
- (void)finish {
    while (list.count > cursor) {
        [list.lastObject removeFromSuperlayer];
        [list removeLastObject];
    }
    active = nil;
}
- (void)reset {
    cursor = 0;
    [self finish];
}
@end
static void planeFill(Canvas *c, Draw *d) {
    WUIPlanes *stack = (__bridge WUIPlanes *)c->planes;
    WUIPlane *l = [stack acquire:1];
    l.frame = [stack->owner convertRectToLayer:NSMakeRect(d->x, d->y, d->w, d->h)];
    l.backgroundColor = rgb(d->color).CGColor;
    l.opacity = d->op == 10 ? d->size : 1;
    l.cornerRadius = d->op == 1 ? d->size : 0;
}
static int planeCommand(void *ctx, const void *command) {
    Canvas *c = ctx;
    const WuiVector *v = command;
    WUIPlanes *stack = (__bridge WUIPlanes *)c->planes;
    NSView *view = stack->owner;
    if (v->op == VEND) {
#ifdef WUI_VIEW
        rasterizingRow = NO;
#endif
        if (!stack->active || !c->ctx)
            return 1;
        CGImageRef img = CGBitmapContextCreateImage(c->ctx);
        CGContextRelease(c->ctx);
        c->ctx = NULL;
        WUIPlane *l = stack->active;
        stack->active = nil;
        if (!img) {
            l.contents = nil;
            l.stamp = 0;
            return 1;
        }
        l.contents = (__bridge id)img;
        CGImageRelease(img);
        return 0;
    }
    if (c->ctx)
        return 1;
    if (stack->overflow)
        return 2;
    CGRect b = CGRectMake(v->dest.x, v->dest.y, v->dest.w, v->dest.h);
    if (v->op == VTILE) {
        if (b.size.width < 1 || b.size.height < 1)
            return 1;
        if (view.bounds.size.width * view.bounds.size.height / (b.size.width * b.size.height) >
            4096) {
            stack->overflow = YES;
            return 0;
        }
        WUIPlane *l = [stack acquire:2];
        l.frame = view.layer.bounds;
        l.masksToBounds = YES;
        l.opacity = 1;
        CAReplicatorLayer *cols = (id)l.sublayers.firstObject;
        if (!cols) {
            cols = [CAReplicatorLayer layer];
            CAReplicatorLayer *rows = [CAReplicatorLayer layer];
            [rows addSublayer:[CALayer layer]];
            [cols addSublayer:rows];
            [l addSublayer:cols];
        }
        CAReplicatorLayer *rows = (id)cols.sublayers.firstObject;
        CALayer *tile = rows.sublayers.firstObject;
        cols.frame = l.bounds;
        rows.frame = l.bounds;
        b = [view convertRectToLayer:b];
        CGFloat dx = b.size.width, dy = b.size.height;
        b.origin.x = fmod(b.origin.x, dx);
        b.origin.y = fmod(b.origin.y, dy);
        if (b.origin.x > 0)
            b.origin.x -= dx;
        if (b.origin.y > 0)
            b.origin.y -= dy;
        tile.frame = b;
        if (l.stamp != v->id) {
            CGImageRef image = bitmap(v);
            if (!image)
                return 1;
            tile.contents = (__bridge id)image;
            CGImageRelease(image);
            l.stamp = v->id;
        }
        cols.instanceCount = ceil(l.bounds.size.width / dx) + 2;
        rows.instanceCount = ceil(l.bounds.size.height / dy) + 2;
        cols.instanceTransform = CATransform3DMakeTranslation(dx, 0, 0);
        rows.instanceTransform = CATransform3DMakeTranslation(0, dy, 0);
        return 0;
    }
    // VBEGIN uses b=(visible Y, visible height) only for complete row images.
    BOOL row = v->b.y > 0;
    CGRect visible = row ? CGRectMake(b.origin.x,v->b.x,b.size.width,v->b.y)
                         : CGRectIntersection(b, view.bounds);
    if (CGRectIsEmpty(visible))
        return 2;
    CGFloat scale = c->scale;
    BOOL scalable = v->a.x > 0 && v->a.y > 0 && v->a.x * v->a.y * scale * scale <= 300000;
    CGRect r = (row || scalable) ? b : NSIntegralRect(visible);
    size_t w = ceil(MAX(r.size.width, scalable ? v->a.x : 0) * scale),
           h = ceil(MAX(r.size.height, scalable ? v->a.y : 0) * scale);
    if (!w || !h || w > 16384 || h > 16384 || w * h > 16777216 ||
        stack->used + 4 * w * h > 12 * 1024 * 1024 || stack->cursor >= 192) {
        stack->overflow = YES;
        return 2;
    }
    WUIPlane *l = [stack acquire:3];
    CGRect dst = [view convertRectToLayer:row ? visible : r];
    CGRect crop = row ? CGRectMake(0, (visible.origin.y - b.origin.y) / b.size.height,
                                    1, visible.size.height / b.size.height)
                      : CGRectMake(0, 0, 1, 1);
    if (!CGRectEqualToRect(l.contentsRect, crop))
        l.contentsRect = crop;
    BOOL hit = v->id && l.contents && l.stamp == v->id && l.contentsScale == scale &&
               CGImageGetWidth((__bridge CGImageRef)l.contents) == w &&
               CGImageGetHeight((__bridge CGImageRef)l.contents) == h &&
               (row || scalable || CGRectContainsRect(view.bounds, b));
    if (!CGRectEqualToRect(l.frame,dst)) l.frame = dst;
    if (l.contentsScale != scale) l.contentsScale = scale;
    stack->used += w * h * 4;
    if (hit)
        return 2;
    l.stamp = (row || scalable || CGRectContainsRect(view.bounds, b)) ? v->id : 0;
    l.bytes = w * h * 4;
    c->ctx = CGBitmapContextCreate(NULL, w, h, 8, 0, stack->colors,
                                   kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
    if (!c->ctx) {
        l.contents = nil;
        l.stamp = 0;
        return 1;
    }
#ifdef WUI_VIEW
    rasterizingRow = row;
#endif
    stack->active = l;
    CGFloat sx = w / r.size.width, sy = h / r.size.height;
    CGContextTranslateCTM(c->ctx, -NSMinX(r) * sx, NSMaxY(r) * sy);
    CGContextScaleCTM(c->ctx, sx, -sy);
    // Row backings already map b exactly to the bitmap, including an edge
    // slice. Only ordinary planes can have an expanded integral backing.
    if (!row)
        CGContextClipToRect(c->ctx, b);
    return 0;
}

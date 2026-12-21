// Imported inside WUIContent. The layer tree is mutated only on the main
// thread. A stripe owns an immutable image, never a pointer to Rust storage.
- (void)dropScroll {
    [strip removeFromSuperlayer];
    strip = nil;
    [rail removeFromSuperlayer];
    rail = nil;
    [footer removeFromSuperlayer];
    footer = nil;
}
- (CALayer *)slice:(NSRect)rect {
    CGFloat scale = self.window.backingScaleFactor;
    size_t w = llround(rect.size.width * scale), h = llround(rect.size.height * scale);
    if (!w || !h)
        return nil;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(
        NULL, w, h, 8, 0, space, kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
    CGColorSpaceRelease(space);
    if (!ctx)
        return nil;
    CGContextTranslateCTM(ctx, -NSMinX(rect) * scale, NSMaxY(rect) * scale);
    CGContextScaleCTM(ctx, scale, -scale);
    [self paint:rect ctx:ctx];
    CGImageRef image = CGBitmapContextCreateImage(ctx);
    CGContextRelease(ctx);
    if (!image)
        return nil;
    CALayer *layer = [CALayer layer];
    layer.contentsScale = scale;
    layer.opaque = YES;
    layer.frame = [self convertRectToLayer:rect];
    layer.contents = (__bridge id)image;
    CGImageRelease(image);
    return layer;
}
- (BOOL)roll:(WuiScroll)hint within:(NSRect)region {
    WuiRect q = hint.content;
    NSRect content = NSMakeRect(q.x, q.y, q.w, q.h);
    CGFloat scale = self.window.backingScaleFactor, dy = hint.delta;
    // The RAM cap covers the list, two auxiliary strips, and at most two
    // partially visible edge images. Reject excessive or subpixel motion.
#ifdef WUI_VIEW
    // Large jumps would allocate most of the viewport again within two frames.
    if (fabs(dy) * 3 >= q.h)
        return NO;
#endif
    if (rollsThisTurn >= 3 || !presented || (patch && NSIntersectsRect(region,patchBounds)) || self.needsDisplay || !self.layer || !dy ||
        q.w <= 0 || q.h <= 0 || fabs(dy) >= q.h || !NSEqualPoints(content.origin, region.origin) ||
        !NSContainsRect(self.bounds, region) || !NSContainsRect(region, content) ||
        !NSEqualRects(NSIntegralRect(region), region) ||
        !NSEqualRects(NSIntegralRect(content), content) || dy * scale != round(dy * scale) ||
        dy != round(dy) || region.size.width * region.size.height * scale * scale > 450000)
        return NO;
    if (strip && (stripScale != scale || !NSEqualRects(scrollBounds, region) ||
                  !NSEqualRects(contentBounds, content)))
        return NO;
    // The compositor cannot retire images until control returns to the
    // event loop. Bound outstanding updates even during synchronous bursts.
    if (rollsThisTurn++ == 0) {
        dispatch_async(dispatch_get_main_queue(), ^{
          self->rollsThisTurn = 0;
        });
    }
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    BOOL fresh = !strip;
    if (fresh) {
        scrollBounds = region;
        contentBounds = content;
        stripScale = scale;
        strip = [CALayer layer];
        strip.masksToBounds = YES;
        strip.frame = [self convertRectToLayer:content];
        [self.layer addSublayer:strip];
    }
    // Do not accumulate a layer per trackpad tick. Rebase when the visible
    // region is fragmented or retained edge images exceed the byte budget.
    CGFloat shift = self.layer.isGeometryFlipped ? -dy : dy;
    CGFloat retained = 0;
    CALayer *spare = nil;
    for (NSUInteger i = strip.sublayers.count; i > 0; --i) {
        CALayer *s = strip.sublayers[i - 1];
        CGRect frame = s.frame;
        frame.origin.y += shift;
        if (CGRectIntersectsRect(frame, strip.bounds)) {
            s.frame = frame;
            retained += frame.size.height;
        } else if (!spare)
            spare = s;
        else {
            s.contents = nil;
            [s removeFromSuperlayer];
        }
    }
    if (strip.sublayers.count >= 24 || retained + fabs(dy) > q.h * 1.75) {
        for (CALayer *s in strip.sublayers)
            s.contents = nil;
        strip.sublayers = nil;
        spare = nil;
        fresh = YES;
    }
    NSRect band = content;
    if (!fresh) {
        band.size.height = fabs(dy);
        if (dy > 0)
            band.origin.y = NSMaxY(content) - dy;
    }
    frameID++;
    beginTextFrame();
    // Split the initial viewport so partially visible edges cannot pin a
    // full-window image during a long scroll or change of direction.
    BOOL complete = YES;
    CGFloat end = NSMaxY(band);
    while (band.origin.y < end) {
        band.size.height = MIN(end - band.origin.y, fresh ? MAX(128, ceil(q.h / 8)) : q.h);
        CALayer *piece = [self slice:band];
        if (!piece) {
            complete = NO;
            break;
        }
        CGRect frame = piece.frame;
        frame.origin.x -= strip.frame.origin.x;
        frame.origin.y -= strip.frame.origin.y;
        piece.frame = frame;
        if (spare) {
            spare.frame = frame;
            spare.contents = piece.contents;
            spare = nil;
        } else
            [strip addSublayer:piece];
        band.origin.y += band.size.height;
    }
    NSRect side = NSMakeRect(NSMaxX(content), q.y, NSMaxX(region) - NSMaxX(content), q.h);
    NSRect foot =
        NSMakeRect(q.x, NSMaxY(content), region.size.width, NSMaxY(region) - NSMaxY(content));
    CALayer *newRail = [self slice:side], *newFooter = [self slice:foot];
    if (rail)
        rail.contents = newRail.contents;
    else if (newRail) {
        rail = newRail;
        [self.layer addSublayer:rail];
    }
    if (footer)
        footer.contents = newFooter.contents;
    else if (newFooter) {
        footer = newFooter;
        [self.layer addSublayer:footer];
    }
    BOOL ok = complete && (NSIsEmptyRect(side) || newRail) && (NSIsEmptyRect(foot) || newFooter);
    finishTextFrame();
    if (!ok)
        [self dropScroll];
    [CATransaction commit];
#ifdef WUI_TEST
    if (ok)
        frameCount++;
#endif
    return ok;
}

// Real AppKit view. Enable readback separately from performance measurement.
#define wui_test unusedDeskProbe
#include "desk-probe.m"
#undef wui_test
static void action(WUIContent *v, int kind, CGFloat x, CGFloat y, CGFloat amount) {
    [v send:kind code:0 flags:0 at:NSMakePoint(x, y) delta:NSMakePoint(0, amount) value:nil];
    [v displayIfNeeded];
}
static void sequence(NSWindow *w, WUIContent *v, int i) {
    @autoreleasepool {
        if (i == 0) {
            statline("idle");
            shot(v, "canvas");
            action(v, WUI_DOWN, 162, 197, 0);
            statline("begin");
        }
        if (i == 100) {
            action(v, WUI_UP, 162, 197, 0);
            statline("node");
            shot(v, "returned");
            tap(v, 363, 281); // Selection can also be restored by undo.
            tap(v, 874, 32);
            shot(v, "selected");
            // Re-select the middle of the original cubic.
            tap(v, 375, 294);
            action(v, WUI_DOWN, 385.35, 238, 0);
            statline("handle");
        }
        if (i == 200) {
            action(v, WUI_UP, 408, 182, 0);
            statline("curve");
            shot(v, "curve");
            tap(v, 874, 32);
            shot(v, "undo");
            tap(v, 912, 32);
            shot(v, "redo");
            statline("wheel");
        }
        const int end = getenv("WUI_LONG_ZOOM") ? 2200 : 300;
        if (i > 200 && i < end && i % 100 == 0)
            statline("zoom_cycle");
        if (i == end) {
            statline("zoom");
            if (!getenv("WUI_SHOTS")) {
                tap(v, 1050, 34);
                press(v, WUI_RETURN);
                [v insertText:@"创意节点" replacementRange:NSMakeRange(NSNotFound, 0)];
                [v displayIfNeeded];
                statline("typing");
                for (unsigned j = 0; j < 80; j++)
                    @autoreleasepool {
                        unsigned n = frameCount;
                        double start = ticks();
                        if (j % 2 == 0)
                            [v insertText:@"测" replacementRange:NSMakeRange(NSNotFound, 0)];
                        else
                            press(v, WUI_BACKSPACE);
                        [v displayIfNeeded];
                        if (frameCount <= n)
                            exit(14);
                        printf("INPUT,%d,%.5f\n", j, ticks() - start);
                    }
                statline("typed");
                press(v, WUI_ESC);
                tap(v, 874, 32);
            }
            action(v, WUI_DOWN, 395, 555, 0);
            action(v, WUI_DRAG, 425, 530, 0);
            action(v, WUI_UP, 425, 530, 0);
            shot(v, "pan");
            tap(v, 186, 702);
            tap(v, 1050, 34);
            shot(v, "new");
            press(v, WUI_RETURN);
            [v setMarkedText:@"输入"
                   selectedRange:NSMakeRange(2, 0)
                replacementRange:NSMakeRange(NSNotFound, 0)];
            [v displayIfNeeded];
            if (!v.hasMarkedText)
                exit(12);
            [v insertText:@"创意节点" replacementRange:NSMakeRange(NSNotFound, 0)];
            [v displayIfNeeded];
            shot(v, "name");
            press(v, WUI_RETURN);
            shot(v, "named");
            [w setContentSize:NSMakeSize(780, 545)];
            [v displayIfNeeded];
            tap(v, 186, 507);
            shot(v, "small");
            statline("complete");
            puts("OK");
            fflush(stdout);
            [w close];
            return;
        }
        const unsigned frames = frameCount;
        double t = ticks();
        if (i < 100) {
            float a = (i < 50 ? i + 1 : 99 - i) / 50.f;
            action(v, WUI_DRAG, 162 + 70 * a, 197 + 48 * a, 0);
        } else if (i < 200) {
            float a = (i - 99) / 100.f;
            action(v, WUI_DRAG, 385.35 + 22.65 * a, 238 - 56 * a, 0);
        } else
            action(v, WUI_SCROLL, 530, 360, i % 100 < 50 ? -2 : 2);
        double cost = ticks() - t;
        if (frameCount <= frames)
            exit(13);
        printf("%s,%d,%.5f\n", i < 100 ? "NODE" : i < 200 ? "CURVE" : "ZOOM", i, cost);
        dispatch_after(
            dispatch_time(DISPATCH_TIME_NOW, (int64_t)(MAX(0., 1000. / 60 - cost) * 1e6)),
            dispatch_get_main_queue(), ^{
              sequence(w, v, i + 1);
            });
    }
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFront:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      statline("settled");
      unsigned n = frameCount;
      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        if (frameCount != n)
            exit(11);
        sequence(w, v, 0);
      });
    });
}

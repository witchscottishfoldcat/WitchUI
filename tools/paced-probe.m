// A separate wall-clock test. Return to the native event loop between actions.
#define wui_test originalProbe
#include "desk-probe.m"
#undef wui_test

static void paced(NSWindow *w, WUIContent *v, int k) {
    if (k == 0)
        statline("begin");
    if (k == 180) {
        statline("scroll");
        tap(v, 893, 43);
        [v insertText:@"组件联调" replacementRange:NSMakeRange(NSNotFound, 0)];
        [v displayIfNeeded];
        statline("edit");
    }
    if (k == 270) {
        statline("typed");
        puts("OK");
        fflush(stdout);
        [w close];
        return;
    }
    unsigned prev = frameCount;
    double t = ticks();
    if (k < 180)
        [v send:WUI_SCROLL
             code:0
            flags:0
               at:NSMakePoint(590, 350)
            delta:NSMakePoint(0, k < 90 ? 64 : -64)
            value:nil];
    else if (k % 2 == 0)
        [v insertText:@"测" replacementRange:NSMakeRange(NSNotFound, 0)];
    else
        press(v, WUI_BACKSPACE);
    [v displayIfNeeded];
    double duration = ticks() - t;
    if (prev == frameCount)
        exit(77);
    printf("%s,%d,%.5f\n", k < 180 ? "SCROLL" : "EDIT", k, duration);
    double delay = MAX(0., (k < 180 ? 1000. / 60 : 1000. / 30) - duration);
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(delay * NSEC_PER_MSEC)),
                   dispatch_get_main_queue(), ^{
                     paced(w, v, k + 1);
                   });
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFront:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      statline("idle");
      paced(w, v, 0);
    });
}

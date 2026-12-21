#define wui_test legacyDeskTest
#include "desk-probe.m"
#undef wui_test
static void closeCycle(int i, NSWindow *first) {
    if (i == 100) {
        if (windows.count != 1)
            exit(82);
        statline("reopened");
        puts("OK");
        fflush(stdout);
        [first close];
        return;
    }
    @autoreleasepool {
        NSWindow *w = openWindow();
        if (!w || windows.count != 2)
            exit(81);
        [w.contentView displayIfNeeded];
        [w close];
        if ((i + 1) % 10 == 0) {
            reclaim();
            statline("cycle");
        }
    }
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 50000000), dispatch_get_main_queue(), ^{
      closeCycle(i + 1, first);
    });
}
static void checkStudio(NSWindow *w, WUIContent *v) {
    statline("idle");
    shot(v, "studio");
    unsigned n = frameCount;
    tap(v, 934, 272);
    tap(v, 930, 368);
    tap(v, 920, 432);
    tap(v, 913, 501);
    shot(v, "multiply");
    statline("blur");
    tap(v, 1024, 367);
    tap(v, 1010, 599);
    shot(v, "lighten");
    tap(v, 1025, 534);
    tap(v, 1030, 185);
    shot(v, "flat");
    tap(v, 682, 680);
    shot(v, "original");
    tap(v, 872, 33);
    [w setContentSize:NSMakeSize(870, 681)];
    [v displayIfNeeded];
    if (frameCount <= n)
        exit(80);
    shot(v, "narrow");
    statline("resized");
    [w setContentSize:NSMakeSize(1080, 722)];
    [v displayIfNeeded];
    if (getenv("WUI_CYCLES")) {
        closeCycle(0, w);
        return;
    }
    if (getenv("WUI_FILE")) {
        NSString *path = [NSString stringWithUTF8String:getenv("WUI_FILE")];
        [v send:WUI_FILE code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:path];
        [v displayIfNeeded];
        unsigned prior = frameCount;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
          if (frameCount <= prior)
              exit(83);
          shot(v, "import");
          statline("imported");
          puts("OK");
          fflush(stdout);
          [w close];
        });
        return;
    }
    statline("complete");
    puts("OK");
    fflush(stdout);
    [w close];
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFront:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      checkStudio(w, v);
    });
}

// macOS native integration test. Only built into the diagnostic desk example.
#include <libproc.h>
#include <sys/resource.h>
static void check(BOOL value, int failure) {
    if (!value)
        exit(failure);
}
static void measureWindows(const char *stage) {
    struct rusage_info_v4 r = {0};
    check(proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&r) == 0, 80);
    check(committed->cost <= textBudget && building->cost <= textBudget, 81);
    printf("%s,%lu,%.4f,%.4f,%zu\n", stage, (unsigned long)windows.count, r.ri_phys_footprint / 1e6,
           r.ri_lifetime_max_phys_footprint / 1e6, committed->cost);
    fflush(stdout);
}
static void later(void (^f)(void)) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 180 * NSEC_PER_MSEC), dispatch_get_main_queue(),
                   f);
}
static void clickAt(WUIContent *v, int x, int y) {
    for (int k = WUI_DOWN; k <= WUI_UP; k += 2) {
        [v send:k code:0 flags:0 at:NSMakePoint(x, y) delta:NSZeroPoint value:nil];
        [v displayIfNeeded];
    }
}
static void cycle(NSWindow *keep, int left) {
    check(windows.count == 1 && [windows firstObject] == keep, 82);
    if (!left) {
        measureWindows("remaining");
        WUIContent *v = (WUIContent *)keep.contentView;
        check(v->host && !v->closing, 83);
        unsigned before = frameCount;
        [v send:WUI_SCROLL
             code:0
            flags:0
               at:NSMakePoint(440, 285)
            delta:NSMakePoint(0, 208)
            value:nil];
        [v displayIfNeeded];
        check(frameCount > before, 84);
        puts("OK");
        fflush(stdout);
        [keep close];
        return;
    }
    check(wui_post(WUI_NEW, 0), 85);
    later(^{
      check(windows.count == 2, 86);
      measureWindows("reopen");
      NSWindow *extra = windows.lastObject;
      check(extra != keep, 87);
      check(wui_post(WUI_REMOVE, ((WUIContent *)extra.contentView)->serial), 88);
      later(^{
        cycle(keep, left - 1);
      });
    });
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFront:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      measureWindows("one");
      clickAt(v, 890, 45);
      [v insertText:@"Alpha" replacementRange:NSMakeRange(NSNotFound, 0)];
      [v displayIfNeeded];
      float first = v->caret.x;
      check(first > 322, 89);
      measureWindows("edited");
      NSEvent *e = [NSEvent keyEventWithType:NSEventTypeKeyDown
                                    location:NSZeroPoint
                               modifierFlags:NSEventModifierFlagCommand
                                   timestamp:0
                                windowNumber:w.windowNumber
                                     context:nil
                                  characters:@"n"
                 charactersIgnoringModifiers:@"n"
                                   isARepeat:NO
                                     keyCode:45];
      check([v performKeyEquivalent:e], 90);
      measureWindows("requested");
      dispatch_async(dispatch_get_main_queue(), ^{
        measureWindows("created");
      });
      later(^{
        measureWindows("visible");
        check(windows.count == 2, 91);
        NSWindow *other = windows.lastObject;
        WUIContent *second = (WUIContent *)other.contentView;
        check(second->host->state != v->host->state, 92);
        clickAt(second, 890, 45);
        [second insertText:@"Independent field" replacementRange:NSMakeRange(NSNotFound, 0)];
        [second displayIfNeeded];
        check(second->caret.x > first + 20 && v->caret.x == first, 93);
        [second send:WUI_KEY_DOWN code:WUI_ESC flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
        [second displayIfNeeded];
        measureWindows("two");
        check(wui_post(WUI_ACTIVATE, v->serial) && wui_post(WUI_NEW, 0), 94);
        later(^{
          check(windows.count == 3 && v->caret.x == first, 95);
          measureWindows("three");
          [windows.lastObject close];
          [w close];
          check(!wui_post(WUI_REFRESH, 1), 96);
          check(wui_post(WUI_TRIM, 0), 97);
          later(^{
            const char *value = getenv("WUI_CYCLES");
            cycle(other, value ? MAX(1, MIN(1000, atoi(value))) : 4);
          });
        });
      });
    });
}

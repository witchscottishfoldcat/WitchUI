// Native integration checks, independent of the application state and model.
#include <libproc.h>
#include <sys/resource.h>
static double cpu(void) { return clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID) / 1e6; }
static double ticks(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e6; }
static void statline(const char *tag) {
    struct rusage_info_v4 r = {0};
    if (proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&r) != 0)
        abort();
    printf("STAT,%s,%u,%.4f,%.4f,%.4f\n", tag, frameCount, r.ri_phys_footprint / 1e6,
           r.ri_lifetime_max_phys_footprint / 1e6, cpu());
    fflush(stdout);
}
static void shot(WUIContent *v, const char *name) {
    if (!getenv("WUI_SHOTS"))
        return;
    NSBitmapImageRep *image = [v bitmapImageRepForCachingDisplayInRect:v.bounds];
    [v cacheDisplayInRect:v.bounds toBitmapImageRep:image];
    NSString *path = [NSString stringWithFormat:@"%s/%s.png", getenv("WUI_SHOTS"), name];
    [[image representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:path
                                                                              atomically:YES];
}
static void tap(WUIContent *v, int x, int y) {
    for (int k = WUI_DOWN; k <= WUI_UP; k += 2) {
        [v send:k code:0 flags:0 at:NSMakePoint(x, y) delta:NSZeroPoint value:nil];
        [v displayIfNeeded];
    }
}
static void press(WUIContent *v, unsigned code) {
    [v send:WUI_KEY_DOWN code:code flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
    [v displayIfNeeded];
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFront:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      statline("idle");
      shot(v, "desk");
      unsigned start = frameCount;
      statline("begin");
      for (int i = 0; i < 200; i++)
          @autoreleasepool {
              double t = ticks();
              [v send:WUI_SCROLL
                   code:0
                  flags:0
                     at:NSMakePoint(590, 350)
                  delta:NSMakePoint(0, i < 100 ? 208 : -208)
                  value:nil];
              [v displayIfNeeded];
              if (getenv("WUI_MOVING") &&
                  (i == 0 || i == 1 || i == 5 || i == 99 || i == 101 || i == 199)) {
                  char file[40];
                  snprintf(file, sizeof(file), "scroll-%03d", i);
                  shot(v, file);
              }
              printf("SCROLL,%d,%.5f\n", i, ticks() - t);
          }
      if (frameCount != start + 200)
          exit(11);
      statline("scroll");
      tap(v, 900, 105);
      shot(v, "filter");
      press(v, WUI_ESC);
      tap(v, 893, 43);
      shot(v, "create");
      [v setMarkedText:@"测试"
             selectedRange:NSMakeRange(2, 0)
          replacementRange:NSMakeRange(NSNotFound, 0)];
      [v displayIfNeeded];
      if (!v.hasMarkedText || v->caret.x < 315)
          exit(12);
      [v insertText:@"组件联调" replacementRange:NSMakeRange(NSNotFound, 0)];
      [v displayIfNeeded];
      if (v.hasMarkedText)
          exit(13);
      statline("edit");
      start = frameCount;
      for (int i = 0; i < 120; i++)
          @autoreleasepool {
              double t = ticks();
              if (i % 2 == 0)
                  [v insertText:@"测" replacementRange:NSMakeRange(NSNotFound, 0)];
              else
                  press(v, WUI_BACKSPACE);
              [v displayIfNeeded];
              printf("EDIT,%d,%.5f\n", i, ticks() - t);
          }
      if (frameCount != start + 120)
          exit(14);
      statline("typed");
      shot(v, "typed");
      press(v, WUI_RETURN);
      tap(v, 250, 198);
      tap(v, 400, 104);
      [v insertText:@"组件联调" replacementRange:NSMakeRange(NSNotFound, 0)];
      [v displayIfNeeded];
      shot(v, "filtered");
      press(v, WUI_ESC);
      tap(v, 93, 660);
      [w setContentSize:NSMakeSize(760, 545)];
      [v displayIfNeeded];
      shot(v, "compact");
      statline("complete");
      puts("OK");
      [w close];
    });
}

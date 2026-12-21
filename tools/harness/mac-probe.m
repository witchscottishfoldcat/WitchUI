// Compiled only by tools/probe.sh. No timers or measurement code in normal builds.
#include <libproc.h>
#include <sys/resource.h>
static void sample(const char *tag) {
    struct rusage_info_v4 r = {0};
    if (proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&r) != 0)
        abort();
    printf("%s,%u,%.4f,%.4f,%.4f\n", tag, frameCount, r.ri_phys_footprint / 1e6,
           r.ri_lifetime_max_phys_footprint / 1e6,
           clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID) / 1e6);
    fflush(stdout);
}
static void check(BOOL ok, const char *msg) {
    if (!ok) {
        fprintf(stderr, "failed %s\n", msg);
        exit(4);
    }
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFront:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      check(frameCount > 0, "first frame");
      unsigned initial = frameCount;
      sample("settled");
      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        sample("idle");
        check(frameCount == initial, "no idle redraws");
        if (getenv("WUI_SHOT")) {
            NSBitmapImageRep *image = [v bitmapImageRepForCachingDisplayInRect:v.bounds];
            [v cacheDisplayInRect:v.bounds toBitmapImageRep:image];
            [[image representationUsingType:NSBitmapImageFileTypePNG properties:@{}]
                writeToFile:[NSString stringWithUTF8String:getenv("WUI_SHOT")]
                 atomically:YES];
        }
        unsigned start = frameCount;
        for (int i = 0; i < 200; i++)
            @autoreleasepool {
                [v send:WUI_SCROLL
                     code:0
                    flags:0
                       at:NSMakePoint(100, 300)
                    delta:NSMakePoint(0, i < 100 ? 208 : -208)
                    value:nil];
                [v displayIfNeeded];
            }
        check(frameCount == start + 200, "scroll redraw");
        sample("scrolled");
        [v send:WUI_DOWN code:0 flags:0 at:NSMakePoint(414, 40) delta:NSZeroPoint value:nil];
        [v setMarkedText:@"测"
               selectedRange:NSMakeRange(1, 0)
            replacementRange:NSMakeRange(NSNotFound, 0)];
        [v displayIfNeeded];
        check(v.hasMarkedText && v->caret.x > 420, "composition and caret");
        [v insertText:@"10000" replacementRange:NSMakeRange(NSNotFound, 0)];
        [v displayIfNeeded];
        check(!v.hasMarkedText && v->caret.x > 430, "commit");
        [v send:WUI_KEY_DOWN code:WUI_RETURN flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
        [v displayIfNeeded];
        [w setContentSize:NSMakeSize(540, 480)];
        [v displayIfNeeded];
        check(v.bounds.size.width == 540, "resize");
        sample("interacted");
        [w close];
      });
    });
}

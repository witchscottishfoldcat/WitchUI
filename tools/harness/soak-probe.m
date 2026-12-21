// Wall-clock, single-window mixed workload. Each action takes the normal native
// event path. No screenshots, allocator resets or synthetic clock advancement.
#define wui_test deskTest
#include "desk-probe.m"
#undef wui_test
static double beginTime, cpu0, duration, reportAt;
static unsigned long cycles, scrolls, edits, scrollLate, editLate, menus, saves, toggles;
static double maxScroll, maxEdit;
static void requireState(BOOL ok, int code) {
    if (!ok) {
        fprintf(stderr, "CHECK_FAILED,%d,%lu\n", code, cycles);
        exit(code);
    }
}
static void sampleMix(WUIContent *v, double elapsed) {
    struct rusage_info_v4 r = {0};
    requireState(!proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&r), 71);
    printf("MIX,%.3f,%.5f,%.5f,%.4f,%u,%lu,%lu,%lu,%lu,%lu,%lu,%lu,%lu,%.4f,%.4f,%.1f\n",
           elapsed / 1e3, r.ri_phys_footprint / 1e6, r.ri_lifetime_max_phys_footprint / 1e6,
           cpu() - cpu0, frameCount, cycles, scrolls, edits, saves, menus, toggles, scrollLate,
           editLate, maxScroll, maxEdit, v.window.backingScaleFactor);
    fflush(stdout);
}
static void wheel(WUIContent *v, CGFloat dy) {
    double start = ticks();
    [v send:WUI_SCROLL code:0 flags:0 at:NSMakePoint(590, 350) delta:NSMakePoint(0, dy) value:nil];
    [v displayIfNeeded];
    double ms = ticks() - start;
    maxScroll = MAX(maxScroll, ms);
    scrollLate += ms > 1000. / 60.;
    scrolls++;
}
static void mixStep(NSWindow *w, WUIContent *v, int k) {
    @autoreleasepool {
        double start = ticks(), elapsed = start - beginTime;
        if (elapsed >= reportAt || elapsed >= duration) {
            sampleMix(v, elapsed);
            reportAt = elapsed + 5000;
        }
        requireState(windows.count == 1 && NSEqualSizes(v.bounds.size, NSMakeSize(1000, 704)) &&
                         w.backingScaleFactor == 1,
                     72);
        if (elapsed >= duration) {
            requireState(cycles > 0 && edits > 0 && saves > 0 && toggles > 0, 73);
            puts("OK");
            fflush(stdout);
            [w close];
            return;
        }
        NSRange autoRange = NSMakeRange(NSNotFound, 0);
        double delay = 1000. / 60.;
        if (k < 120)
            wheel(v, k < 60 ? 64 : -64);
        else if (k < 124) {
            for (int j = 0; j < 20; j++)
                @autoreleasepool {
                    wheel(v, k < 122 ? 208 : -208);
                }
        } else if (k == 124) {
            tap(v, 900, 105);
            press(v, WUI_DOWN);
            press(v, WUI_RETURN);
            menus++;
        } else if (k == 126) {
            tap(v, 900, 105);
            press(v, WUI_UP);
            press(v, WUI_RETURN);
        } else if (k == 128)
            tap(v, 893, 43);
        else if (k == 130) {
            [v setMarkedText:@"组装" selectedRange:NSMakeRange(1, 0) replacementRange:autoRange];
            [v displayIfNeeded];
            requireState(
                v.hasMarkedText && v.markedRange.length == 2 && v.selectedRange.location == 1, 74);
        } else if (k == 132) {
            [v insertText:@"组件联调" replacementRange:v.markedRange];
            [v displayIfNeeded];
            requireState(!v.hasMarkedText && v.selectedRange.location == 4, 75);
        } else if (k >= 134 && k < 214) {
            delay = 1000. / 30.;
            if (k % 2 == 0)
                [v insertText:(k % 4 == 0 ? @"测" : @"🦀") replacementRange:autoRange];
            else
                press(v, WUI_BACKSPACE);
            [v displayIfNeeded];
            double ms = ticks() - start;
            edits++;
            editLate += ms > 1000. / 60.;
            maxEdit = MAX(maxEdit, ms);
        } else if (k == 214) {
            requireState(v.selectedRange.location == 4, 76);
            press(v, WUI_RETURN);
            saves++;
        } else if (k == 216) {
            tap(v, 250, 193);
            toggles++;
        } else if (k == 218) {
            tap(v, 400, 104);
            [v insertText:@"组件联调" replacementRange:autoRange];
            [v displayIfNeeded];
            requireState(v.selectedRange.location == 4, 77);
        } else if (k == 220)
            press(v, WUI_ESC);
        else if (k == 222 || k == 224 || k == 226)
            tap(v, 860, 155);
        else if (k == 228)
            tap(v, 90, 660);
        else if (k == 241)
            tap(v, 65, 154);
        else if (k == 258)
            tap(v, 65, 110);
        else if (k == 278)
            tap(v, 392, 192);
        else if (k == 280)
            press(v, WUI_ESC);
        if (++k == 288) {
            cycles++;
            k = 0;
        }
        double ms = MAX(0., delay - (ticks() - start));
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(ms * NSEC_PER_MSEC)),
                       dispatch_get_main_queue(), ^{
                         mixStep(w, v, k);
                       });
    }
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFront:nil];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      duration = 1000. * (getenv("WUI_SECONDS") ? atof(getenv("WUI_SECONDS")) : 1800.);
      requireState(isfinite(duration) && duration >= 10, 78);
      (void)v.accessibilityChildren;
      printf("seconds,footprint_MB,peak_MB,CPU_ms,frames,cycles,scrolls,edits,saves,menus,toggles,"
             "scroll_slow,edit_slow,max_scroll_ms,max_edit_ms,scale\n");
      beginTime = ticks();
      cpu0 = cpu();
      mixStep(w, v, 0);
    });
}

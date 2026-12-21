// Native integration and timing probe. All events use the public host bridge.
#define wui_test desk_test
#include "desk-probe.m"
#undef wui_test
static void scrollStep(WUIContent *v, int i) {
    [v send:WUI_SCROLL
         code:0
        flags:0
           at:NSMakePoint(510, 530)
        delta:NSMakePoint(0, (i / 90) % 2 ? -38 : 38)
        value:nil];
    [v displayIfNeeded];
}
static void dragStep(WUIContent *v, int x0, int y0, int x, int y) {
    [v send:WUI_DOWN code:0 flags:0 at:NSMakePoint(x0, y0) delta:NSZeroPoint value:nil];
    [v send:WUI_DRAG code:0 flags:0 at:NSMakePoint(x, y) delta:NSZeroPoint value:nil];
    [v send:WUI_UP code:0 flags:0 at:NSMakePoint(x, y) delta:NSZeroPoint value:nil];
    [v displayIfNeeded];
}
static void playProbe(NSWindow *w, WUIContent *v, int i) {
    BOOL animate = !getenv("WUI_SCROLL_ONLY"), scroll = !getenv("WUI_ANIM_ONLY");
    int steps = getenv("WUI_STEPS") ? atoi(getenv("WUI_STEPS")) : 180;
    if (!i) {
        statline("idle");
        shot(v, "player");
        if (animate)
            tap(v, 582, 301);
        statline("start");
        printf("VISIBLE,%d,%d,%d,%d\n", !!(w.occlusionState & NSWindowOcclusionStateVisible),
               v->clockSuspended, !!v->clockLink, !!v->clockTimer);
    }
    if (i < steps) {
        if (scroll) {
            double t = ticks();
            scrollStep(v, i);
            printf("SCROLL,%d,%.5f\n", i, ticks() - t);
        }
        if (i % 60 == 59)
            statline("run");
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 16666667), dispatch_get_main_queue(), ^{
          playProbe(w, v, i + 1);
        });
        return;
    }
    statline("moving");
    if (animate && v->ticksDelivered < 2)
        exit(31);
    if (!animate && v->ticksDelivered)
        exit(32);
    if (!animate || !scroll) {
        puts("OK");
        [w close];
        return;
    }
    dragStep(v, 456, 205, 753, 205);
    dragStep(v, 870, 302, 870, 272);
    tap(v, 650, 301);
    tap(v, 519, 34);
    dispatch_after(
        dispatch_time(DISPATCH_TIME_NOW, 120 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
          tap(v, 420, 34);
          dispatch_after(
              dispatch_time(DISPATCH_TIME_NOW, 550 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
                shot(v, "next");
                statline("interrupt");
                tap(v, 754, 400);
                [v setMarkedText:@"输入"
                       selectedRange:NSMakeRange(2, 0)
                    replacementRange:NSMakeRange(NSNotFound, 0)];
                [v displayIfNeeded];
                if (!v.hasMarkedText || v->caret.x < 710)
                    exit(33);
                [v insertText:@"Quiet" replacementRange:NSMakeRange(NSNotFound, 0)];
                [v displayIfNeeded];
                shot(v, "filter");
                statline("ime");
                [v insertText:@"中文" replacementRange:NSMakeRange(NSNotFound, 0)];
                [v displayIfNeeded];
                press(v, WUI_BACKSPACE);
                press(v, WUI_BACKSPACE);
                statline("committed");
                press(v, WUI_ESC);
                tap(v, 582, 301);
                dispatch_after(
                    dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
                      statline("pause");
                      unsigned ticks0 = v->ticksDelivered, frames = frameCount;
                      int seconds = getenv("WUI_IDLE_TEST") ? 30 : 1;
                      dispatch_after(dispatch_time(DISPATCH_TIME_NOW, seconds * NSEC_PER_SEC),
                                     dispatch_get_main_queue(), ^{
                                       printf("REST,%u,%u\n", v->ticksDelivered - ticks0,
                                              frameCount - frames);
                                       if (v->ticksDelivered != ticks0)
                                           exit(34);
                                       puts("OK");
                                       [w close];
                                     });
                    });
              });
        });
}
static void otherWindows(NSWindow *w, WUIContent *v) {
    if (!wui_post(WUI_NEW, 0) || !wui_post(WUI_NEW, 0))
        exit(41);
    dispatch_after(
        dispatch_time(DISPATCH_TIME_NOW, 500 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
          if (windows.count != 3)
              exit(42);
          [w makeKeyAndOrderFront:nil];
          tap(v, 582, 301);
          WUIContent *a = windows[1].contentView, *b = windows[2].contentView;
          dispatch_after(
              dispatch_time(DISPATCH_TIME_NOW, 450 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
                printf("WINDOWS,%u,%u,%u\n", v->ticksDelivered, a->ticksDelivered,
                       b->ticksDelivered);
                if (!v->ticksDelivered || a->ticksDelivered || b->ticksDelivered)
                    exit(43);
                printf("KEY,%d,%d,%ld,%d\n", w.keyWindow, NSApp.active,
                       (long)NSApp.activationPolicy,
                       [w standardWindowButton:NSWindowMiniaturizeButton].enabled);
                BOOL hide = getenv("WUI_HIDE") != NULL;
                if (hide)
                    [w orderOut:nil];
                else
                    [w performMiniaturize:nil];
                dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 1600 * NSEC_PER_MSEC),
                               dispatch_get_main_queue(), ^{
                                 unsigned before = v->ticksDelivered;
                                 printf("MINI,%d,%d,%d,%d\n", w.miniaturized, v->clockSuspended,
                                        !!v->clockLink, !!v->clockTimer);
                                 if ((hide ? w.visible : !w.miniaturized) || v->clockLink ||
                                     v->clockTimer || !v->clockSuspended)
                                     exit(44);
                                 dispatch_after(
                                     dispatch_time(DISPATCH_TIME_NOW, 500 * NSEC_PER_MSEC),
                                     dispatch_get_main_queue(), ^{
                                       if (v->ticksDelivered != before)
                                           exit(45);
                                       puts("HIDDEN,0");
                                       if (!hide)
                                           [w deminiaturize:nil];
                                       [w orderFrontRegardless];
                                       dispatch_after(
                                           dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC),
                                           dispatch_get_main_queue(), ^{
                                             if (v->ticksDelivered <= before)
                                                 exit(46);
                                             [w close];
                                             if (v->clockLink || v->clockTimer || v->host)
                                                 exit(47);
                                             [b.window close];
                                             puts("OK");
                                             [a.window close];
                                           });
                                     });
                               });
              });
        });
}

void wui_test(NSWindow *w, WUIContent *v) {
    if (getenv("WUI_THREE") || getenv("WUI_FOREGROUND")) {
        [NSApp activateIgnoringOtherApps:YES];
        [w makeKeyAndOrderFront:nil];
    } else
        [w orderFrontRegardless];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      printf("SCREEN,%.1f,%ld\n", w.backingScaleFactor, (long)w.screen.maximumFramesPerSecond);
      if (getenv("WUI_THREE"))
          otherWindows(w, v);
      else
          playProbe(w, v, 0);
    });
}

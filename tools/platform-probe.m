// Native text services, accessibility and geometry. No synthetic system input.
#define wui_test legacyDeskProbe
#include "desk-probe.m"
#undef wui_test
static void verify(BOOL condition, int code) {
    if (!condition) {
        fprintf(stderr, "FAILED %d\n", code);
        exit(code);
    }
}
static void later(void (^body)(void)) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 120 * NSEC_PER_MSEC), dispatch_get_main_queue(),
                   body);
}
static id<NSAccessibility> findAX(NSArray *children, NSString *query, int depth) {
    if (!depth)
        return nil;
    for (id<NSAccessibility> child in children) {
        NSString *label = child.accessibilityTitle;
        if ([label containsString:query] || [child.accessibilityRole isEqualToString:query])
            return child;
        id match = findAX(child.accessibilityChildren, query, depth - 1);
        if (match)
            return match;
    }
    return nil;
}
static NSString *client(WUIContent *v) {
    NSRange actual;
    NSAttributedString *s = [v attributedSubstringForProposedRange:NSMakeRange(0, 4096)
                                                       actualRange:&actual];
    return s.string;
}
static void checkIME(NSWindow *w, WUIContent *v, BOOL editor) {
    NSRange automatic = NSMakeRange(NSNotFound, 0);
    if (editor)
        press(v, WUI_HOME);
    [v insertText:@"汉👩‍💻é" replacementRange:automatic];
    [v displayIfNeeded];
    NSUInteger start = v.selectedRange.location;
    printf("CLIENT,%s,%lu\n", client(v).UTF8String, (unsigned long)start);
    verify(start == [@"汉👩‍💻é" length], 51);
    [v setMarkedText:@"中文" selectedRange:NSMakeRange(1, 0) replacementRange:automatic];
    [v displayIfNeeded];
    verify(NSEqualRanges(v.markedRange, NSMakeRange(start, 2)) &&
               v.selectedRange.location == start + 1,
           52);
    verify([client(v) hasPrefix:@"汉👩‍💻é中文"], 53);
    NSRect first = [v firstRectForCharacterRange:v.selectedRange actualRange:NULL];
    NSPoint origin = w.frame.origin;
    [w setFrameOrigin:NSMakePoint(origin.x + 19, origin.y + 9)];
    NSRect after = [v firstRectForCharacterRange:v.selectedRange actualRange:NULL];
    verify(fabs(NSMinX(after) - NSMinX(first) - (w.frame.origin.x - origin.x)) < 1 &&
               after.size.height > 1,
           54);
    for (NSScreen *screen in NSScreen.screens) {
        [w setFrameOrigin:NSMakePoint(screen.visibleFrame.origin.x + 12,
                                      screen.visibleFrame.origin.y + 18)];
        [v displayIfNeeded];
        NSRect caret = [v firstRectForCharacterRange:v.selectedRange actualRange:NULL];
        verify(v.hasMarkedText && NSIntersectsRect(w.frame, caret), 55);
        printf("SCREEN,%.1f,%.1f,%.1f\n", w.backingScaleFactor, caret.origin.x, caret.origin.y);
    }
    [w setFrameOrigin:origin];
    [v insertText:@"中文" replacementRange:v.markedRange];
    [v displayIfNeeded];
    verify(!v.hasMarkedText && v.selectedRange.location == start + 2, 56);
    [v insertText:@"かな" replacementRange:NSMakeRange(1, 5)];
    [v displayIfNeeded];
    verify([client(v) hasPrefix:@"汉かなé中文"], 57);
    [v setMarkedText:@"候选" selectedRange:NSMakeRange(2, 0) replacementRange:automatic];
    [v setMarkedText:@"" selectedRange:NSMakeRange(0, 0) replacementRange:automatic];
    verify(!v.hasMarkedText && [client(v) hasPrefix:@"汉かなé中文"], 58);
    printf("IME,OK,%s\n", client(v).UTF8String);
    shot(v, "ime");
}
static void editorScroll(NSWindow *w, WUIContent *v, int k) {
    int steps = getenv("WUI_STEPS") ? atoi(getenv("WUI_STEPS")) : 180;
    if (!k)
        statline("begin");
    if (k == steps) {
        statline("scroll");
        if (getenv("WUI_JUMP")) {
            tap(v, 953, 24);
            shot(v, "middle");
            [v insertText:@"千行测试" replacementRange:NSMakeRange(NSNotFound, 0)];
            [v displayIfNeeded];
            tap(v, 1010, 24);
            shot(v, "end");
            tap(v, 840, 24);
            verify([client(v) hasPrefix:@"汉かなé中文"], 70);
            statline("jump");
        }
        puts("OK");
        [w close];
        return;
    }
    double t = ticks();
    [v send:WUI_SCROLL
         code:0
        flags:0
           at:NSMakePoint(520, 470)
        delta:NSMakePoint(0, k < steps / 2 ? 86 : -86)
        value:nil];
    [v displayIfNeeded];
    printf("SCROLL,%d,%.5f\n", k, ticks() - t);
    if (k == 5 || k == 18 || k == 64 || k == steps - 1) {
        char file[30];
        snprintf(file, sizeof(file), "scroll-%03d", k);
        shot(v, file);
    }
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 16666667), dispatch_get_main_queue(), ^{
      editorScroll(w, v, k + 1);
    });
}
static void runChecks(NSWindow *w, WUIContent *v, BOOL editor) {
    checkIME(w, v, editor);
    statline("edit");
    for (int i = 0; i < 90; i++)
        @autoreleasepool {
            double t = ticks();
            if (i % 2 == 0)
                [v insertText:@"测" replacementRange:NSMakeRange(NSNotFound, 0)];
            else
                press(v, WUI_BACKSPACE);
            [v displayIfNeeded];
            printf("EDIT,%d,%.5f\n", i, ticks() - t);
        }
    statline("typed");
    if (editor) {
        editorScroll(w, v, 0);
        return;
    }
    press(v, WUI_RETURN);
    tap(v, 396, 104);
    [v insertText:@"かな" replacementRange:NSMakeRange(NSNotFound, 0)];
    [v displayIfNeeded];
    shot(v, "filtered");
    verify([client(v) isEqualToString:@"かな"], 59);
    printf("FILTER,OK\n");
    puts("OK");
    [w close];
}
void wui_test(NSWindow *w, WUIContent *v) {
    [w orderFrontRegardless];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC), dispatch_get_main_queue(), ^{
      BOOL editor = getenv("WUI_EDITOR") != NULL;
      statline("idle");
      shot(v, "initial");
      if (!getenv("WUI_READ")) {
          if (!editor)
              tap(v, 900, 43);
          runChecks(w, v, editor);
          return;
      }
      (void)v.accessibilityChildren;
      later(^{
        NSArray *children = v.accessibilityChildren;
        printf("AX,children,%lu\n", (unsigned long)children.count);
        if (editor) {
            verify(findAX(children, @"AXTextArea", 8) != nil, 60);
            runChecks(w, v, YES);
            return;
        }
        id<NSAccessibility> add = findAX(children, @"新建任务", 8);
        verify(add != nil, 61);
        verify(add.accessibilityFrame.size.width > 40, 62);
        verify([add accessibilityPerformPress], 63);
        later(^{
          id<NSAccessibility> name = findAX(v.accessibilityChildren, @"AXTextField", 8);
          verify(name != nil, 64);
          [name setAccessibilityValue:@"VoiceOver"];
          later(^{
            verify([client(v) isEqualToString:@"VoiceOver"], 65);
            [name setAccessibilitySelectedTextRange:NSMakeRange(0, 9)];
            later(^{
              verify(NSEqualRanges(v.selectedRange, NSMakeRange(0, 9)), 66);
              printf("AX,actions,OK\n");
              runChecks(w, v, NO);
            });
          });
        });
      });
    });
}

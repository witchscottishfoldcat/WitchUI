// All native ranges are UTF-16 offsets into the current editing client.
- (BOOL)textState:(WuiText *)out {
    return host && host->text(host->state, out, NULL, NULL);
}
- (void)edit:(id)value preedit:(NSRange)sel replace:(NSRange)r {
    if (!host || closing)
        return;
    NSString *s = [value isKindOfClass:NSString.class] ? value : [value string];
    NSData *data = [s dataUsingEncoding:NSUTF8StringEncoding];
    if (!data)
        return;
    WuiIme edit = {data.bytes,
                   data.length,
                   sel.location == NSNotFound ? -1 : (int64_t)sel.location,
                   (int64_t)sel.length,
                   r.location == NSNotFound ? -1 : (int64_t)r.location,
                   (int64_t)r.length};
    int response =
        host->event(host->state, WUI_IME, 0, 0, 0, 0, 0, 0, (const char *)&edit, sizeof(edit));
    [self applyResponse:response];
    if (sel.location != NSNotFound) {
        if (self.needsDisplay)
            [self displayIfNeeded];
        [self.inputContext invalidateCharacterCoordinates];
    }
}
- (void)insertText:(id)value replacementRange:(NSRange)r {
    marked = nil;
    selection = NSMakeRange(0, 0);
    [self edit:value preedit:NSMakeRange(NSNotFound, 0) replace:r];
}
- (void)setMarkedText:(id)value selectedRange:(NSRange)sel replacementRange:(NSRange)r {
    marked = [[value isKindOfClass:NSString.class] ? value : [value string] copy];
    if (sel.location == NSNotFound)
        sel = NSMakeRange(marked.length, 0);
    selection = sel;
    [self edit:marked preedit:sel replace:r];
}
- (void)unmarkText {
    if (marked.length)
        [self insertText:marked replacementRange:NSMakeRange(NSNotFound, 0)];
}
- (BOOL)hasMarkedText {
    return marked.length > 0;
}
- (NSRange)markedRange {
    WuiText t;
    if ([self textState:&t])
        return NSMakeRange(t.marked < 0 ? NSNotFound : (NSUInteger)t.marked, t.marked_length);
    return NSMakeRange(marked.length ? 0 : NSNotFound, marked.length);
}
- (NSRange)selectedRange {
    WuiText t;
    if ([self textState:&t])
        return NSMakeRange(t.selected, t.length);
    return selection;
}
- (NSArray *)validAttributesForMarkedText {
    return @[];
}
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)r
                                                actualRange:(NSRangePointer)a {
    if (!host || r.location == NSNotFound)
        return nil;
    WuiText t;
    NSMutableData *bytes = [NSMutableData data];
    if (!host->text(host->state, &t, (__bridge void *)bytes, copyClientText))
        return nil;
    NSString *s = [[NSString alloc] initWithData:bytes encoding:NSUTF8StringEncoding];
    if (!s || r.location > s.length)
        return nil;
    r.length = MIN(r.length, s.length - r.location);
    if (r.length)
        r = [s rangeOfComposedCharacterSequencesForRange:r];
    if (a)
        *a = r;
    return [[NSAttributedString alloc] initWithString:[s substringWithRange:r]];
}
- (NSUInteger)characterIndexForPoint:(NSPoint)p {
    NSPoint local = [self convertPoint:[self.window convertPointFromScreen:p] fromView:nil];
    NSRect box =
        NSInsetRect(NSMakeRect(caret.x, caret.y, MAX(1, caret.w), MAX(1, caret.h)), -4, -2);
    return NSPointInRect(local, box) ? self.selectedRange.location : NSNotFound;
}
- (NSRect)firstRectForCharacterRange:(NSRange)r actualRange:(NSRangePointer)a {
    if (self.needsDisplay && !closing)
        [self displayIfNeeded];
    if (a)
        *a = NSMakeRange(NSMaxRange(self.selectedRange), 0);
    NSRect box = NSMakeRect(caret.x, caret.y, MAX(1, caret.w), MAX(1, caret.h));
    return [self.window convertRectToScreen:[self convertRect:box toView:nil]];
}

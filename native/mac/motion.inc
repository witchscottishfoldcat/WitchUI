// The view follows its display. Never retain a running link for a hidden window.
- (void)stopClock {
    [clockLink invalidate];
    clockLink = nil;
    [clockTimer invalidate];
    clockTimer = nil;
}
- (void)scheduleClock:(BOOL)wanted {
    if (!wanted || closing || clockSuspended) {
        if (clockLink || clockTimer)
            [self stopClock];
        return;
    }
    if (clockLink || clockTimer)
        return;
    if (!coarse) if (@available(macOS 14.0, *)) {
        clockLink = [self displayLinkWithTarget:self selector:@selector(stepClock:)];
        if (clockLink) {
            [clockLink addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
            return;
        }
    }
    clockTimer = [NSTimer timerWithTimeInterval:(coarse ? 1.0 : 1.0 / 60.0) target:self
                                     selector:@selector(stepClock:) userInfo:nil repeats:NO];
    [NSRunLoop.mainRunLoop addTimer:clockTimer forMode:NSRunLoopCommonModes];
}
- (void)stepClock:(id)sender {
    if (closing || clockSuspended || (sender != clockLink && sender != clockTimer))
        return;
    clockTimer = nil;
#ifdef WUI_MOTION_PROBE
    ticksDelivered++;
    printf("TICK,%llu,%u,%.5f\n",(unsigned long long)serial, ticksDelivered,
           clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e6);
#endif
    [self send:WUI_TICK code:NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion
         flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
}
- (void)suspendClock {
    if (!host || closing || clockSuspended)
        return;
    clockSuspended = YES;
    [self stopClock];
    host->event(host->state, WUI_SUSPEND, 0, 0, 0, 0, 0, 0, NULL, 0);
}
- (void)windowDidChangeOcclusionState:(NSNotification *)notice {
    if (!host || closing)
        return;
    if (!(self.window.occlusionState & NSWindowOcclusionStateVisible) || self.window.miniaturized) {
        [self suspendClock];
        return;
    }
    if (!clockSuspended) return;
    clockSuspended = NO;
    [self send:WUI_RESUME code:0 flags:0 at:NSZeroPoint delta:NSZeroPoint value:nil];
}
- (void)windowDidDeminiaturize:(NSNotification *)notice {
    [self windowDidChangeOcclusionState:notice];
}

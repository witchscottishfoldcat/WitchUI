// Diagnostic translation unit. The SDK compiles its own host unless requested.
#import <Cocoa/Cocoa.h>
#ifndef WUI_TEST
#define WUI_TEST 1
#endif
static NSApplicationActivationPolicy wui_test_policy(void) {
#ifdef WUI_MOTION_PROBE
    if (getenv("WUI_THREE") || getenv("WUI_FOREGROUND"))
        return NSApplicationActivationPolicyRegular;
#endif
    return NSApplicationActivationPolicyAccessory;
}
#ifdef WUI_MOTION_PROBE
static void recordTick(uint64_t serial, unsigned count) {
    printf("TICK,%llu,%u,%.5f\n", (unsigned long long)serial, count,
           clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1e6);
}
#define WUI_TICK_HOOK recordTick
#endif
#include "mac/window.m"

#ifdef WUI_TEST
#ifdef WUI_SOAK
#include "soak-probe.m"
#elif defined(WUI_PLATFORM)
#include "platform-probe.m"
#elif defined(WUI_MOTION_PROBE)
#include "motion-probe.m"
#elif defined(WUI_STUDIO_TEST)
#include "studio-probe.m"
#elif defined(WUI_CANVAS)
#include "canvas-probe.m"
#elif defined(WUI_MULTI)
#include "windows-probe.m"
#elif defined(WUI_PACED)
#include "paced-probe.m"
#elif defined(WUI_DESK)
#include "desk-probe.m"
#else
#include "mac-probe.m"
#endif
#endif

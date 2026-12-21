// Only the developer driver can install a synthetic input timer.
#ifndef WUI_TRACE
#error Windows diagnostics require the telemetry feature
#endif
#include "windows/renderer.h"
#include <psapi.h>
#define WUI_HARNESS_METHODS "windows.inc"
#include "windows/window.cpp"

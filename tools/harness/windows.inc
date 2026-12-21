// Diagnostic-only native input generator. Never installed by a normal build.
static constexpr UINT_PTR probeTimer = 0x574D;
unsigned step = 0;
bool probing = false;
void sample(const char *tag) {
    PROCESS_MEMORY_COUNTERS_EX m{};
    m.cb = sizeof(m);
    FILETIME start, end, k, u;
    if (!GetProcessMemoryInfo(GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS *)&m, sizeof(m)) ||
        !GetProcessTimes(GetCurrentProcess(), &start, &end, &k, &u))
        return;
    auto units = [](FILETIME t) { return (uint64_t(t.dwHighDateTime) << 32) | t.dwLowDateTime; };
    fprintf(stderr, "WINDOW,%s,%u,%llu,%.4f,%zu,%zu,%zu,%u\n", tag, step,
            (unsigned long long)frameID, (units(k) + units(u)) / 10000., m.PrivateUsage,
            m.WorkingSetSize, m.PeakWorkingSetSize, GetDpiForWindow(hwnd));
}
void probeStep() {
    if (step == 0) {
        sample("begin");
        x = 162;
        y = 197;
        send(WUI_DOWN);
    }
    if (step == 100) {
        send(WUI_UP);
        sample("node");
        x = 385.35f;
        y = 238;
        send(WUI_DOWN);
    }
    if (step == 200) {
        send(WUI_UP);
        sample("curve");
        x = 530;
        y = 360;
    }
    if (step == 300) {
        KillTimer(hwnd, probeTimer);
        sample("complete");
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
        return;
    }
    if (step < 100) {
        float a = (step < 50 ? step + 1 : 99 - step) / 50.f;
        x = 162 + 70 * a;
        y = 197 + 48 * a;
        send(WUI_DRAG);
    } else if (step < 200) {
        float a = (step - 99) / 100.f;
        x = 385.35f + 22.65f * a;
        y = 238 - 56 * a;
        send(WUI_DRAG);
    } else
        send(WUI_SCROLL, 0, 0, step < 250 ? -2.f : 2.f);
    UpdateWindow(hwnd);
    ++step;
}

bool handleTestTimer(WPARAM id) {
    if (!probing || id != probeTimer)
        return false;
    probeStep();
    return true;
}
void onTestWindowShown() {
    if (serial == 1 && GetEnvironmentVariableW(L"WUI_CANVAS_PROBE", nullptr, 0) > 0)
        probing = SetTimer(hwnd, probeTimer, 17, nullptr) != 0;
}

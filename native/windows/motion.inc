        // Share a one-shot wake across windows but keep independent deadlines.
        // Don't wait on a timer while an input message is ready.
        LARGE_INTEGER now;
        QueryPerformanceCounter(&now);
        LONGLONG nextWake = 0;
        for (auto &w : group.windows) {
            if (!w->alive || !w->animating)
                continue;
            if (IsIconic(w->hwnd) || !IsWindowVisible(w->hwnd)) {
                w->syncClock(true);
                continue;
            }
            if (w->wake <= now.QuadPart) {
                BOOL animate = TRUE;
                SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &animate, 0);
                auto display = MonitorFromWindow(w->hwnd, MONITOR_DEFAULTTONEAREST);
                if (display != w->display) {
                    MONITORINFOEXW monitor{};
                    monitor.cbSize = sizeof(monitor);
                    DEVMODEW mode{};
                    mode.dmSize = sizeof(mode);
                    if (GetMonitorInfoW(display, reinterpret_cast<MONITORINFO *>(&monitor)) &&
                        EnumDisplaySettingsW(monitor.szDevice, ENUM_CURRENT_SETTINGS, &mode) &&
                        mode.dmDisplayFrequency >= 30 && mode.dmDisplayFrequency <= 240)
                        w->hz = mode.dmDisplayFrequency;
                    w->display = display;
                }
                w->send(WUI_TICK, !animate);
                if (w->alive)
                    UpdateWindow(w->hwnd);
                if (!w->alive || !w->animating)
                    continue;
                w->wake = now.QuadPart + freq.QuadPart / (w->coarse ? 1 : w->hz);
            }
            if (!nextWake || w->wake < nextWake)
                nextWake = w->wake;
        }
        if (nextWake) {
            if (!timer) {
                timer = CreateWaitableTimerExW(nullptr, nullptr, 2, TIMER_ALL_ACCESS);
                if (!timer)
                    timer = CreateWaitableTimerW(nullptr, FALSE, nullptr);
            }
            QueryPerformanceCounter(&now);
            if (nextWake <= now.QuadPart) {
                if (!PeekMessageW(&msg, nullptr, 0, 0, PM_NOREMOVE))
                    continue;
            } else {
                LARGE_INTEGER due;
                due.QuadPart = -((nextWake - now.QuadPart) * 10000000 / freq.QuadPart + 1);
                bool armed = timer && SetWaitableTimer(timer, &due, 0, nullptr, nullptr, FALSE);
                deadline.QuadPart = nextWake;
                DWORD result = MsgWaitForMultipleObjectsEx(armed ? 1 : 0, armed ? &timer : nullptr,
                    armed ? INFINITE : (DWORD)(1 - due.QuadPart / 10000), QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                if (result != (armed ? WAIT_OBJECT_0 + 1 : WAIT_OBJECT_0))
                    continue;
                if (!PeekMessageW(&msg, nullptr, 0, 0, PM_NOREMOVE))
                    continue;
            }
        } else if (deadline.QuadPart) {
            deadline.QuadPart = 0;
            if (timer)
                CancelWaitableTimer(timer);
        }

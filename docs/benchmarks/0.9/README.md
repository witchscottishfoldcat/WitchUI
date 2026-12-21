# WitchUI 0.9 Desk benchmarks

[Raw paced samples](paced.csv) · [Raw burst samples](burst.csv) · [Reproduction steps](../../RELEASE.md) · [简体中文](README.zh-CN.md)

These measurements cover the 0.9 candidate before the source packages were split. The test used a single 1000 × 704 Desk window at 1× on an Apple M6 running macOS 27.2.1. Results are specific to this workload, hardware and display scale.

## Thirty-minute mixed workload

| Build | Seconds | Cycles | Scrolls | Edits | Peak MB | End MB | Mean process CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [First candidate](first-mixed.csv) | 1,800.012 | 278 | 55,658 | 22,240 | 21.23 | 17.25 | 6.61% |
| [Partitioned modal rendering](final-mixed.csv) | 1,800.005 | 278 | 55,619 | 22,240 | 18.45 | 16.38 | 6.29% |

The first build exceeded the 20 MB target. The second split the full-window modal bitmap into five separately updated regions. The runs overlapped in time, so their CPU measurements are descriptive. The independent 0.8 and 0.9 comparison below ran after both sessions ended.

Each cycle included scrolling, filtering, Chinese preedit, typing and deletion, saving, toggling a checkbox, searching, sorting, density and page changes, and opening and cancelling a dialog. The session began with 10,000 items and retained new tasks until exit.

## 0.8 and 0.9 comparison

Each workload used ten fresh processes per version in alternating order. Values below are medians across runs except for the highest peak. Paced runs used 180 scrolls of 64 points and 90 edits, targeting 60 scrolls and 30 edits per second. Burst runs used 200 synchronous scrolls of 208 points and 120 consecutive edits.

| Metric | Paced 0.8 | Paced 0.9 | Burst 0.8 | Burst 0.9 |
| --- | ---: | ---: | ---: | ---: |
| Idle MB | 12.09 | 12.08 | 12.08 | 12.08 |
| Median peak MB | 15.00 | 13.06 | 16.21 | 15.10 |
| Highest peak MB | 15.06 | 13.14 | 16.30 | 15.19 |
| Scroll CPU ms | 409.53 | 318.88 | 132.41 | 111.37 |
| Edit CPU ms | 43.36 | 42.34 | 1.59 | 1.32 |
| Scroll P95 ms | 2.4738 | 2.0142 | 1.1976 | 0.9419 |
| Edit P95 ms | 0.3490 | 0.3339 | 0.0150 | 0.0125 |
| Scroll P99 ms | 3.5692 | 3.2968 | 3.6765 | 3.3663 |
| Edit P99 ms | 0.3873 | 0.3789 | 0.0190 | 0.0176 |

Memory uses macOS process physical footprint and its lifetime high-water mark in decimal MB. CPU time covers each action phase for the process, with 100% representing one core. Latencies cover the native callback through synchronous drawing submission. They exclude queueing, input method candidate selection, GPU composition and display scanout. These results do not establish an end-to-end latency or memory guarantee for other applications, Windows or other display scales.

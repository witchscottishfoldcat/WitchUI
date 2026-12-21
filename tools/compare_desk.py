"""Build and interleave two trusted SDK checkouts on a Mac with a 1x desktop."""

from __future__ import annotations

import argparse
import csv
import math
import os
import subprocess
import sys
import time
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parents[1]
MODES = {"burst": ("WUI_DESK", 200, 120), "paced": ("WUI_PACED", 180, 90)}
COLUMNS = [
    "variant",
    "run",
    "idle_MB",
    "peak_MB",
    "scroll_CPU_ms",
    "edit_CPU_ms",
    "scroll_p95_ms",
    "edit_p95_ms",
    "scroll_p99_ms",
    "edit_p99_ms",
]


def parse(log: Path, mode: str) -> list[float]:
    rows = list(csv.reader(log.read_text(encoding="utf-8").splitlines()))
    if not rows or rows[-1] != ["OK"]:
        raise ValueError(f"{log}: probe terminated early")
    phases = {r[1]: list(map(float, r[2:])) for r in rows if r[0] == "STAT"}
    _, scrolls, edits = MODES[mode]

    def percentile(tag, expected, q):
        ms = sorted(float(r[-1]) for r in rows if r[0] == tag)
        if len(ms) != expected or not all(t >= 0 and math.isfinite(t) for t in ms):
            raise ValueError(f"{log}: invalid sample set {tag}")
        return ms[math.ceil(q * len(ms)) - 1]

    return [
        phases["idle"][1],
        max(p[2] for p in phases.values()),
        round(phases["scroll"][3] - phases["begin"][3], 4),
        round(phases["typed"][3] - phases["edit"][3], 4),
        *[
            percentile(tag, n, q)
            for q in (0.95, 0.99)
            for tag, n in (("SCROLL", scrolls), ("EDIT", edits))
        ],
    ]


def build(src: Path, target: Path, mode: str) -> Path:
    env = {
        **os.environ,
        "CARGO_TARGET_DIR": str(target),
        "CFLAGS": "-DWUI_TEST -D" + MODES[mode][0],
    }
    subprocess.run(
        [
            "cargo",
            "build",
            "--locked",
            "--release",
            "--features",
            "view,vector,motion,accessibility",
            "--example",
            "desk",
        ],
        cwd=src,
        env=env,
        check=True,
    )
    return target / "release/examples/desk"


def compare(old: Path, output: Path, runs: int):
    if sys.platform != "darwin" or runs < 1:
        raise SystemExit("A macOS desktop and at least one run are required")
    for file in ("desk-probe.m", "paced-probe.m"):
        if (ROOT / "tools" / file).read_bytes() != (old / "tools" / file).read_bytes():
            raise ValueError(f"workload differs: {file}")
    output.mkdir(parents=True, exist_ok=False)
    env = dict(
        os.environ, MallocMaxMagazines="1", MallocSpaceEfficient="1", MallocNanoZone="0"
    )
    for k in ("WUI_MOVING", "WUI_SHOTS"):
        env.pop(k, None)
    # Finish all builds before starting any timed workload.
    binaries = {
        (m, label): build(src, output / "build" / m / label, m)
        for m in MODES
        for label, src in (("old", old), ("new", ROOT))
    }
    for mode in MODES:
        folder = output / mode
        folder.mkdir()
        with (folder / "desk.csv").open("w", newline="", encoding="utf-8") as file:
            writer = csv.writer(file, lineterminator="\n")
            writer.writerow(COLUMNS)
            for i in range(runs):
                for label in ("old", "new") if i % 2 == 0 else ("new", "old"):
                    log = folder / f"{label}-{i}.log"
                    with log.open("w", encoding="utf-8") as stream:
                        subprocess.run(
                            [binaries[mode, label]],
                            check=True,
                            timeout=45,
                            env=env,
                            stdout=stream,
                            stderr=subprocess.STDOUT,
                        )
                    row = [label, i, *parse(log, mode)]
                    writer.writerow(row)
                    file.flush()
                    print(mode, *row, flush=True)
                    time.sleep(0.2)


def report(folder: Path) -> str:
    result = []
    for mode in MODES:
        with (folder / mode / "desk.csv").open(encoding="utf-8") as f:
            rows = list(csv.DictReader(f))
        groups = [
            [r for r in rows if r["variant"] == label] for label in ("old", "new")
        ]
        if not groups[0] or [r["run"] for r in groups[0]] != [
            r["run"] for r in groups[1]
        ]:
            raise ValueError(f"{mode}: incomplete process pairs")
        result.extend(
            [
                "### " + {"burst": "突发操作", "paced": "日常节奏"}[mode],
                "",
                "| 指标 | 0.8 | 0.9 | 变化 |",
                "|---|---:|---:|---:|",
            ]
        )
        for k, title in zip(
            COLUMNS[2:],
            [
                "空闲 MB",
                "进程峰值中位数 MB",
                "滚动 CPU ms",
                "输入 CPU ms",
                "滚动 P95 ms",
                "输入 P95 ms",
                "滚动 P99 ms",
                "输入 P99 ms",
            ],
            strict=True,
        ):
            a, b = [median(float(r[k]) for r in g) for g in groups]
            places = 4 if "_p" in k else 2
            diff = (
                f"{(b - a):+.2f}"
                if k.endswith("MB")
                else f"{(b / a - 1) * 100:+.1f}%"
                if a
                else "—"
            )
            result.append(f"| {title} | {a:.{places}f} | {b:.{places}f} | {diff} |")
        peaks = [[float(r["peak_MB"]) for r in g] for g in groups]
        a, b = map(max, peaks)
        result.append(f"| 最高峰值 MB | {a:.2f} | {b:.2f} | {b - a:+.2f} |")
        result.append(
            f"| ≥20 MB 的轮次 | {sum(x >= 20 for x in peaks[0])} | {sum(x >= 20 for x in peaks[1])} | — |"
        )
        result.append("")
    return "\n".join(result)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("output", type=Path)
    ap.add_argument(
        "--baseline",
        type=Path,
        help="local WitchUI 0.8 checkout (omit to read existing CSVs)",
    )
    ap.add_argument("--runs", type=int, default=10)
    args = ap.parse_args()
    if args.baseline:
        compare(args.baseline.resolve(), args.output.resolve(), args.runs)
    print(report(args.output))

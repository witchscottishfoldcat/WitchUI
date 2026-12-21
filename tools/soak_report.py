"""Validate a completed tools/soak-probe.sh log. Times are measured, not inferred."""

from __future__ import annotations

import argparse
import csv
import json
import math
from itertools import pairwise
from pathlib import Path

FIELDS = [
    "seconds",
    "footprint_MB",
    "peak_MB",
    "CPU_ms",
    "frames",
    "cycles",
    "scrolls",
    "edits",
    "saves",
    "menus",
    "toggles",
    "scroll_slow",
    "edit_slow",
    "max_scroll_ms",
    "max_edit_ms",
    "scale",
]


def read(log: Path, minimum: int) -> list[dict]:
    lines = log.read_text(encoding="utf-8").splitlines()
    if not lines or lines[-1] != "OK":
        raise ValueError("missing clean shutdown marker")
    samples = []
    for row in csv.reader(lines):
        if not row or row[0] != "MIX":
            continue
        sample = dict(zip(FIELDS, map(float, row[1:]), strict=True))
        if not all(math.isfinite(v) and v >= 0 for v in sample.values()):
            raise ValueError("non-finite or negative measurement")
        if sample["scale"] != 1 or sample["peak_MB"] < sample["footprint_MB"]:
            raise ValueError("unexpected screen scale or invalid footprint")
        if samples:
            prior = samples[-1]
            dt = sample["seconds"] - prior["seconds"]
            if not 0 < dt <= 10:
                raise ValueError(f"sampling gap of {dt:.3f} seconds")
            for key in FIELDS[2:]:
                if sample[key] < prior[key]:
                    raise ValueError(f"counter reset: {key}")
            if dt >= 4 and sample["frames"] == prior["frames"]:
                raise ValueError("no native frame during an entire interval")
        samples.append(sample)
    if not samples or samples[0]["seconds"] > 1 or samples[-1]["seconds"] < minimum:
        raise ValueError("run does not cover the requested wall time")
    last = samples[-1]
    cycles = int(last["cycles"])
    if (
        cycles < 1
        or last["scrolls"] < cycles * 200
        or last["edits"] < cycles * 80
        or min(last["saves"], last["menus"], last["toggles"]) < cycles
    ):
        raise ValueError("incomplete mixed workload")
    return samples


def summary(samples: list[dict]) -> dict:
    last = samples[-1]
    return {
        "samples": len(samples),
        **last,
        "time_at_first_peak_s": next(
            s["seconds"] for s in samples if s["peak_MB"] == last["peak_MB"]
        ),
        "below_20_MB": last["peak_MB"] < 20,
        "average_process_cpu_percent": round(
            last["CPU_ms"] / (last["seconds"] * 10), 3
        ),
        "maximum_sample_gap_s": round(
            max(b["seconds"] - a["seconds"] for a, b in pairwise(samples)), 3
        ),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--minimum", type=int, default=1800)
    parser.add_argument("--csv", type=Path)
    parser.add_argument("--require-budget", action="store_true")
    args = parser.parse_args()
    rows = read(args.log, args.minimum)
    result = summary(rows)
    if args.csv:
        with args.csv.open("w", encoding="utf-8", newline="") as dest:
            writer = csv.DictWriter(dest, fieldnames=FIELDS, lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
    print(json.dumps(result, indent=2))
    if args.require_budget and not result["below_20_MB"]:
        raise SystemExit("budget exceeded")

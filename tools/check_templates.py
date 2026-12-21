"""Build and run unit tests in independent projects outside the SDK checkout."""

import argparse
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from create_app import SDK, TEMPLATES, scaffold


def check(root: Path, target: str | None, sdk: Path = SDK):
    if any(root.resolve().is_relative_to(p.resolve()) for p in (SDK, sdk)):
        raise ValueError("the output directory must be outside WitchUI")
    for name in TEMPLATES:
        project = scaffold(name, root / name, sdk)
        print(f"Testing {project}", flush=True)
        try:
            scaffold(name, project, sdk)
        except FileExistsError:
            pass
        else:
            raise RuntimeError("template unexpectedly overwrote a project")

        def cargo(*args, cwd=project):
            subprocess.run(["cargo", *args], cwd=cwd, check=True)

        cargo("fmt", "--check")
        cargo(
            "build", "--locked", "--release", *(["--target", target] if target else [])
        )
        if not target:
            cargo(
                "clippy",
                "--locked",
                "--release",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            )
            cargo("test", "--locked", "--release")
        print(f"OK {name}", flush=True)


if __name__ == "__main__":
    # Redirected Windows output can default to a legacy code page.
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out", type=Path, help="Keep generated projects under this directory."
    )
    parser.add_argument(
        "--target", help="Cross-link only. The default runs tests natively."
    )
    parser.add_argument(
        "--sdk", type=Path, default=SDK, help="Test an extracted standalone SDK"
    )
    args = parser.parse_args()
    if args.out:
        check(args.out, args.target, args.sdk)
    else:
        with tempfile.TemporaryDirectory(prefix="witchui examples ") as tmp:
            os.environ.setdefault("CARGO_TARGET_DIR", str(Path(tmp) / "build"))
            check(Path(tmp) / "独立示例", args.target, args.sdk)

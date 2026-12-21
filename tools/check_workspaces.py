"""Exercise each development project in its own Cargo feature graph."""

import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
for component in ("apps", "tools"):

    def cargo(*args, cwd=ROOT / component):
        subprocess.run(["cargo", *args], cwd=cwd, check=True)

    cargo("fmt", "--check")
    cargo(
        "clippy",
        "--locked",
        "--release",
        "--all-targets",
        "--all-features",
        "--",
        "-D",
        "warnings",
    )
    cargo("test", "--locked", "--release", "--all-targets")
    cargo("test", "--locked", "--release", "--all-features", "--all-targets")
    cargo("build", "--locked", "--release", "--all-features", "--bins")

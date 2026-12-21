"""Check that optional SDK components also work without the feature union."""

import subprocess
from pathlib import Path

root = Path(__file__).resolve().parents[1]
for features in [
    "accessibility",
    "view",
    "vector",
    "effects",
    "svg",
    "image-decode",
    "studio",
]:
    subprocess.run(
        [
            "cargo",
            "check",
            "--release",
            "--locked",
            "--no-default-features",
            "--features",
            features,
            "--lib",
        ],
        cwd=root,
        check=True,
    )
for features in ["motion", "view,accessibility", "view,vector,motion,accessibility"]:
    subprocess.run(
        [
            "cargo",
            "test",
            "--release",
            "--locked",
            "--no-default-features",
            "--features",
            features,
            "--test",
            "api_contract",
            "--test",
            "platform",
            "--test",
            "motion",
        ],
        cwd=root,
        check=True,
    )

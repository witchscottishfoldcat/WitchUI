"""Copy a locked, independent WitchUI application. Requires Python 3.11+."""

from __future__ import annotations

import argparse
import json
import os
import shutil
import sys
from pathlib import Path

SDK = Path(__file__).resolve().parents[1]
TEMPLATES = ("hello", "notebook", "orbit")


def scaffold(template: str, destination: Path, sdk: Path = SDK) -> Path:
    if template not in TEMPLATES:
        raise ValueError(f"unknown template {template!r}")
    source = SDK / "templates" / template
    sdk = sdk.resolve()
    if not (sdk / "Cargo.toml").is_file() or not (sdk / "core/Cargo.toml").is_file():
        raise ValueError("expected the directory containing the SDK manifests")
    # Don't resolve a dangling symlink at the destination or overwrite contents.
    target = destination.absolute()
    target.mkdir(parents=True, exist_ok=False)
    try:
        path = Path(os.path.relpath(sdk, target.resolve())).as_posix()
    except ValueError:  # Windows drives can differ.
        path = sdk.as_posix()
    manifest = (source / "Cargo.toml").read_text(encoding="utf-8")
    marker = 'path = "../.."'
    if manifest.count(marker) != 1:
        raise ValueError("expected one SDK dependency in Cargo.toml")
    manifest = manifest.replace(
        marker, "path = " + json.dumps(path, ensure_ascii=False)
    )
    shutil.copytree(source / "src", target / "src")
    for name in (".gitignore", "Cargo.lock"):
        shutil.copyfile(source / name, target / name)
    (target / "Cargo.toml").write_text(manifest, encoding="utf-8")
    return target


if __name__ == "__main__":
    # Redirected Windows output can default to a legacy code page.
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("template", choices=TEMPLATES)
    parser.add_argument("destination", type=Path)
    parser.add_argument(
        "--sdk", type=Path, default=SDK, help="Path to a separately installed SDK"
    )
    args = parser.parse_args()
    try:
        project = scaffold(args.template, args.destination, args.sdk)
    except FileExistsError:
        parser.error("destination already exists, please choose a new directory")
    print(project)
    print(
        "cargo run --release --locked --manifest-path",
        json.dumps((project / "Cargo.toml").as_posix(), ensure_ascii=False),
    )

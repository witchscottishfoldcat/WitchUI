"""Compile the unchanged examples from a trusted 0.8 SDK against this checkout."""

import argparse
import json
import os
import shutil
import subprocess
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def check(baseline: Path, target: str | None):
    version = tomllib.loads((baseline / "Cargo.toml").read_text(encoding="utf-8"))[
        "package"
    ]["version"]
    if not version.startswith("0.8."):
        raise ValueError("expected a trusted WitchUI 0.8 source checkout")
    with tempfile.TemporaryDirectory(prefix="witchui-08-migration-") as location:
        project = Path(location)
        shutil.copytree(baseline / "examples", project / "examples")
        manifest = """
[workspace]

[package]
name = "witchui-migration"
version = "0.1.0"
edition = "2024"
publish = false

[features]
default = ["view", "motion", "vector", "accessibility"]
view = ["witchui/view"]
telemetry = ["witchui/telemetry"]
motion = ["witchui/motion"]
vector = ["witchui/vector"]
accessibility = ["witchui/accessibility"]

[dependencies]
"""
        manifest += (
            "witchui = { path = "
            + json.dumps(ROOT.as_posix(), ensure_ascii=False)
            + ', features = ["studio"] }\n'
        )
        # The 0.8 desk test painter imports raw::Draw from the core crate directly.
        manifest += (
            "witchui-core = { path = "
            + json.dumps((ROOT / "core").as_posix(), ensure_ascii=False)
            + " }\n"
        )
        (project / "Cargo.toml").write_text(manifest, encoding="utf-8")
        shutil.copyfile(ROOT / "Cargo.lock", project / "Cargo.lock")
        env = dict(os.environ, CARGO_NET_OFFLINE="true")
        # Only the throwaway project's lock may change. Seed it from the SDK.
        args = ["cargo", "build", "--release", "--examples"]
        if target:
            args += ["--target", target]
        subprocess.run(args, cwd=project, env=env, check=True)
        if not target:
            subprocess.run(
                ["cargo", "test", "--locked", "--release", "--examples"],
                cwd=project,
                env=env,
                check=True,
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("--target")
    args = parser.parse_args()
    check(args.baseline, args.target)

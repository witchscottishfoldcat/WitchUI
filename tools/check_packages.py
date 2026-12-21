"""Prove that each archive builds without the other development component."""

import argparse
import json
import os
import subprocess
import sys
import tempfile
from hashlib import sha256
from pathlib import Path
from zipfile import ZipFile

from check_templates import check
from distribute import LAYERS, ROOT, VERSION, files


def verify_assets(directory: Path):
    # Make distribution failures visible before publishing a release or a broken link.
    names = [f"WitchUI-{layer}-{VERSION}.zip" for layer in LAYERS]
    expected = [
        f"{sha256((directory / name).read_bytes()).hexdigest()}  {name}"
        for name in names
    ]
    if (directory / "SHA256SUMS").read_text(encoding="ascii").splitlines() != expected:
        raise ValueError("SHA256SUMS does not match the three source packages")
    for path in (
        ROOT / "README.md",
        ROOT / "README.zh-CN.md",
        ROOT / "SDK.md",
        ROOT / f"docs/releases/v{VERSION}.md",
    ):
        guide = path.read_text(encoding="utf-8")
        for name in [*names, "SHA256SUMS"]:
            if f"/releases/download/v{VERSION}/{name})" not in guide:
                raise ValueError(f"missing release link for {name} in {path}")


def unpack(directory: Path, dest: Path, name: str) -> Path:
    with ZipFile(directory / f"WitchUI-{name}-{VERSION}.zip") as archive:
        expected = ["WitchUI/" + f for f in files()[name]]
        if archive.namelist() != expected or archive.testzip():
            raise ValueError(f"{name}: invalid file list or CRC")
        for f in expected:
            if archive.read(f) != (ROOT / f.removeprefix("WitchUI/")).read_bytes():
                raise ValueError(f"{name}: stale file {f}")
        archive.extractall(dest)
    return dest / "WitchUI"


def check_projects(directory: Path, stage: Path, target: str | None):
    verify_assets(directory)
    sdk = unpack(directory, stage / "独立 SDK", "SDK")
    disallowed = {
        "apps",
        "examples",
        "tools",
        "templates",
        "tests",
        ".github",
        "target",
    }
    if any(disallowed.intersection(p.relative_to(sdk).parts) for p in sdk.rglob("*")):
        raise ValueError("SDK contains development-only files")
    env = os.environ.copy()
    env.pop("WITCHUI_HARNESS", None)
    env["CARGO_TARGET_DIR"] = str(stage / "artifacts")
    target_args = ["--target", target] if target else []

    def build(folder: Path, *args):
        subprocess.run(
            ["cargo", "build", "--release", "--locked", *target_args, *args],
            cwd=folder,
            env=env,
            check=True,
        )

    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--format-version",
                "1",
                "--all-features",
            ],
            cwd=sdk,
            env=env,
        )
    )
    packages = [p for p in metadata["packages"] if p["source"] is None]
    if {p["name"] for p in packages} != {"witchui", "witchui-core"}:
        raise ValueError("unexpected local dependency")
    for pkg in packages:
        if not Path(pkg["manifest_path"]).resolve().is_relative_to(sdk.resolve()):
            raise ValueError("local dependency escaped the archive")
        for item in pkg["targets"]:
            if item["kind"] not in (["lib"], ["custom-build"]):
                raise ValueError(f"Unexpected SDK target: {item['name']}")
    build(sdk, "--lib", "--no-default-features")
    build(sdk, "--workspace", "--all-features", "--lib")
    print("OK SDK default + all features", flush=True)

    # Scaffolded consumers reference the clean SDK before installing any add-ons.
    check(stage / "外部项目", target, sdk)
    apps = unpack(directory, stage / "含应用", "SDK")
    unpack(directory, apps.parent, "Apps")
    build(apps / "apps", "--all-features", "--bins")
    print("OK Apps without DevTools", flush=True)

    tools = unpack(directory, stage / "含工具", "SDK")
    unpack(directory, tools.parent, "DevTools")
    subprocess.run(
        [sys.executable, "tools/verify_release.py"], cwd=tools, env=env, check=True
    )
    build(tools / "tools", "--bin", "native-smoke")
    print("OK DevTools without Apps", flush=True)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=ROOT / "dist")
    parser.add_argument("--target", help="cross-link only")
    args = parser.parse_args()
    os.environ.pop("WITCHUI_HARNESS", None)
    with tempfile.TemporaryDirectory(prefix="witchui-clean-") as tmp:
        os.environ["CARGO_TARGET_DIR"] = str(Path(tmp) / "artifacts")
        check_projects(args.dist.resolve(), Path(tmp), args.target)

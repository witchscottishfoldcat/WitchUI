"""Verify the two packaged crates in consumers outside the checkout, without upload."""

import os
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
from pathlib import Path

from distribute import ROOT, VERSION

CRATES = {"witchui": "SDK.md", "witchui-core": "README.md"}


def unpack(packages: Path, dest: Path, name: str):
    folder = f"{name}-{VERSION}"
    with tarfile.open(packages / f"{folder}.crate") as archive:
        for entry in archive:
            path = Path(entry.name)
            if not entry.isfile() or path.parts[0] != folder or ".." in path.parts:
                raise ValueError(f"unexpected archive entry {entry.name}")
            # Keep this compatible with Python 3.11 without tar extraction filters.
            target = dest / path
            target.parent.mkdir(parents=True, exist_ok=True)
            with archive.extractfile(entry) as source, target.open("xb") as output:
                shutil.copyfileobj(source, output)
    crate = dest / folder
    manifest = tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf-8"))
    pkg = manifest["package"]
    if (pkg["name"], pkg["version"], pkg["license"], pkg["readme"]) != (
        name,
        VERSION,
        "MIT OR Apache-2.0",
        CRATES[name],
    ):
        raise ValueError(f"{name}: incorrect package metadata")
    for license in ("LICENSE-MIT", "LICENSE-APACHE"):
        if (crate / license).read_bytes() != (ROOT / license).read_bytes():
            raise ValueError(f"{name}: license mismatch")
    if not (crate / "THIRD_PARTY_NOTICES.md").stat().st_size:
        raise ValueError(f"{name}: missing notices")
    allowed = {
        "Cargo.toml",
        "Cargo.toml.orig",
        "Cargo.lock",
        ".cargo_vcs_info.json",
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "THIRD_PARTY_NOTICES.md",
        "src",
        pkg["readme"],
    }
    if name == "witchui":
        allowed.update({"native", "build.rs"})
        dep = manifest["dependencies"]["witchui-core"]
        if dep["version"] != "=" + VERSION or "path" in dep:
            raise ValueError("expected exact registry dependency on the matching core")
    extra = {p.name for p in crate.iterdir()} - allowed
    if extra:
        raise ValueError(f"{name}: unexpected files {extra}")
    return (crate / pkg["readme"]).read_text(encoding="utf-8")


def check(stage: Path):
    # A publish dry run may leave only temporary archives or stale package output.
    target = stage / "target"
    os.environ["CARGO_TARGET_DIR"] = str(target)
    subprocess.run(
        ["cargo", "package", "--workspace", "--locked", "--offline"],
        cwd=ROOT,
        check=True,
    )
    readmes = {name: unpack(target / "package", stage, name) for name in CRATES}
    for name, source, features in [
        ("witchui-core", readmes["witchui-core"], []),
        ("witchui", readmes["witchui"], []),
        ("witchui", (ROOT / "README.md").read_text(encoding="utf-8"), ["view"]),
    ]:
        app = stage / "consumer"
        (app / "src").mkdir(parents=True, exist_ok=True)
        code = source.split("```rust\n", 1)[1].split("```", 1)[0]
        (app / "src/main.rs").write_text(code, encoding="utf-8")
        # A local patch stands in for the two unpublished registry versions.
        patch = "\n".join(
            f'{dep} = {{ path = "../{dep}-{VERSION}" }}'
            for dep in CRATES
            if dep == name or dep == "witchui-core"
        )
        (app / "Cargo.toml").write_text(
            f"""[workspace]
[package]
name = "smoke"
version = "0.0.0"
edition = "2024"
publish = false
[dependencies]
{name} = {{ version = "={VERSION}", features = {features} }}
[patch.crates-io]
{patch}
""",
            encoding="utf-8",
        )
        shutil.copyfile(ROOT / "Cargo.lock", app / "Cargo.lock")
        subprocess.run(["cargo", "build", "--offline"], cwd=app, check=True)
        if name == "witchui-core":
            subprocess.run(["cargo", "run", "--offline"], cwd=app, check=True)
        print(f"OK {name} {features} packaged example", flush=True)


if __name__ == "__main__":
    os.environ.pop("WITCHUI_HARNESS", None)
    with tempfile.TemporaryDirectory(prefix="witchui-crates-") as tmp:
        check(Path(tmp))

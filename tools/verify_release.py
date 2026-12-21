"""Check release identity, default dependency boundary and locked license inventory."""

from __future__ import annotations

import argparse
import difflib
import json
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INVENTORY = ROOT / "docs" / "dependencies.tsv"


def metadata(*flags: str) -> dict:
    return json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--locked", "--format-version", "1", *flags], cwd=ROOT
        )
    )


def check(ok: object, reason: str):
    if not ok:
        raise SystemExit(reason)


def inventory(packages: list[dict]) -> str:
    rows = ["name\tversion\tlicense\tsource"]
    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if pkg["source"] is None:
            check(
                pkg["name"] in ("witchui", "witchui-core"),
                "unexpected local dependency",
            )
            continue
        condition = pkg["license"] or pkg["license_file"]
        check(condition, f"missing license metadata: {pkg['name']} {pkg['version']}")
        if not pkg["license"]:
            license_path = Path(pkg["manifest_path"]).parent / pkg["license_file"]
            check(license_path.is_file(), f"license file missing for {pkg['name']}")
            condition = "file: " + license_path.name
        rows.append("\t".join([pkg["name"], pkg["version"], condition, pkg["source"]]))
    return "\n".join(rows) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--refresh", action="store_true", help="write inventory for review"
    )
    parser.add_argument(
        "--publication",
        action="store_true",
        help="also require publishable packages with license metadata",
    )
    args = parser.parse_args()
    all_packages = metadata("--all-features")["packages"]
    local = {p["name"]: p for p in all_packages if p["source"] is None}
    sdk = local["witchui"]
    version = sdk["version"]
    short = ".".join(version.split(".")[:2])
    check(
        local["witchui-core"]["version"] == version, "core and facade versions differ"
    )
    check(not sdk["features"]["default"], "default feature set expanded")
    default = {p["name"] for p in metadata("--no-default-features")["packages"]}
    check(
        default
        == {
            "cc",
            "find-msvc-tools",
            "shlex",
            "unicode-segmentation",
            "witchui",
            "witchui-core",
        },
        f"default dependency boundary changed: {sorted(default)}",
    )
    for file in sorted(ROOT.glob("templates/*/Cargo.toml")):
        dep = tomllib.loads(file.read_text(encoding="utf-8"))["dependencies"]["witchui"]
        check(dep["version"] == "=" + version, f"wrong SDK version in {file}")
    release = tomllib.loads((ROOT / "release.toml").read_text(encoding="utf-8"))
    abi = release["host_abi"]
    check(version == release["version"], "release.toml and Cargo.toml disagree")
    for file, marker in {
        "src/lib.rs": f"pub const HOST_ABI: u32 = {abi};",
        "native/window.h": f"#define WUI_HOST_ABI {abi}u",
        "native/mac/window.m": "h->abi != WUI_HOST_ABI",
        "native/windows/window.cpp": "app->abi != WUI_HOST_ABI",
        "apps/desk/declarative.rs": f"WitchUI Desk {short}",
        "apps/player/main.rs": f"WitchUI {short}",
        "tools/package-mac.sh": f"<string>{version}</string>",
        "tools/platform-windows.ps1": f"WitchUI Desk {short}.exe",
    }.items():
        if file.startswith("apps/") and not (ROOT / "apps").exists():
            continue  # The SDK + DevTools installation does not need demos.
        check(
            marker in (ROOT / file).read_text(encoding="utf-8"),
            f"{file} missing {marker}",
        )
    data = inventory(all_packages)
    if args.refresh:
        INVENTORY.write_text(data, encoding="utf-8", newline="\n")
    stored = INVENTORY.read_text(encoding="utf-8")
    if data != stored:
        print(
            "\n".join(
                difflib.unified_diff(
                    stored.splitlines(),
                    data.splitlines(),
                    fromfile="reviewed",
                    tofile="resolved",
                )
            )
        )
        raise SystemExit(
            "dependency versions or licenses changed; review before --refresh"
        )
    print(
        f"WitchUI {version}, ABI {abi}, {len(data.splitlines()) - 1} locked third-party packages"
    )
    if args.publication:
        for name, pkg in local.items():
            check(pkg["license"] == "MIT OR Apache-2.0", f"{name}: wrong license")
            check(pkg["publish"] == ["crates-io"], f"{name}: wrong registry policy")
            check(pkg["rust_version"] == "1.89", f"{name}: review MSRV and CI")
            check(pkg["readme"] and pkg["documentation"], f"{name}: missing docs")
        for folder in ("core", "apps", "tools"):
            if folder == "apps" and not (ROOT / folder).exists():
                continue
            for filename in ("LICENSE-MIT", "LICENSE-APACHE"):
                original = (ROOT / filename).read_bytes()
                check(
                    original and (ROOT / folder / filename).read_bytes() == original,
                    f"{folder}: {filename} differs from root",
                )
        for manifest in [
            ROOT / "tools/Cargo.toml",
            ROOT / "apps/Cargo.toml",
            *ROOT.glob("templates/*/Cargo.toml"),
        ]:
            if manifest.exists():
                pkg = tomllib.loads(manifest.read_text(encoding="utf-8"))["package"]
                check(
                    pkg.get("publish") is False,
                    f"{manifest}: publishing must stay disabled",
                )
        print("Publication metadata OK. No crates uploaded.")


if __name__ == "__main__":
    main()

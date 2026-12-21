"""Verify the SDK, apps and developer tools keep one-way dependency edges."""

import json
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "release.toml").read_text(encoding="utf-8"))["version"]
APPS = {"canvas", "counter", "desk", "empty", "player", "queue", "studio"}


def main():
    for folder, expected in [(".", set()), ("apps", APPS), ("tools", {"native-smoke"})]:
        src = (ROOT / folder).resolve()
        result = json.loads(
            subprocess.check_output(
                [
                    "cargo",
                    "metadata",
                    "--locked",
                    "--all-features",
                    "--format-version",
                    "1",
                ],
                cwd=src,
            )
        )
        own = [p for p in result["packages"] if p["id"] in result["workspace_members"]]
        bins = {
            t["name"]
            for p in own
            for t in p["targets"]
            if "bin" in t["kind"] or "example" in t["kind"]
        }
        if bins != expected:
            raise ValueError(f"Unexpected application boundary for {folder}: {bins}")
        local = {p["name"]: p for p in result["packages"] if p["source"] is None}
        names = {"witchui", "witchui-core"}
        if folder != ".":
            names.add("witchui-" + folder)
        if set(local) != names or any(p["version"] != VERSION for p in local.values()):
            raise ValueError(f"Local crates or versions disagree for {folder}")
        if Path(local["witchui"]["manifest_path"]).resolve() != ROOT / "Cargo.toml":
            raise ValueError(f"Unexpected SDK path in {folder}")
        print(f"OK {folder}  {sorted(bins)}")


if __name__ == "__main__":
    main()

"""Build three disjoint source archives. No Git checkout or system archiver needed."""

from __future__ import annotations

import argparse
import os
import stat
import sys
import tomllib
import zipfile
from hashlib import sha256
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "release.toml").read_text(encoding="utf-8"))["version"]
LAYERS = ("SDK", "Apps", "DevTools")


def scoped_files(directory: str, extensions: set[str]) -> set[str]:
    names = set()
    for path in (ROOT / directory).rglob("*"):
        local = path.relative_to(ROOT)
        if set(local.parts) & {"target", "__pycache__", ".git", ".ruff_cache"}:
            continue
        if path.is_file() and (path.suffix in extensions or path.name in extensions):
            names.add(local.as_posix())
    return names


def files() -> dict[str, list[str]]:
    sdk = set((ROOT / "tools/sdk-files.txt").read_text(encoding="utf-8").splitlines())
    allowed = {
        "Cargo.toml",
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "THIRD_PARTY_NOTICES.md",
        "core/LICENSE-MIT",
        "core/LICENSE-APACHE",
        "core/THIRD_PARTY_NOTICES.md",
        "core/README.md",
        "Cargo.lock",
        "core/Cargo.toml",
        "SDK.md",
        "release.toml",
        "build.rs",
        "docs/dependencies.tsv",
    }
    for directory in ("src", "core/src", "native"):
        allowed |= scoped_files(directory, {".rs", ".h", ".inc", ".m", ".cpp"})
    if sdk != allowed:
        raise SystemExit(
            f"Review SDK file list before packaging: {sorted(sdk ^ allowed)}"
        )
    manifests = {
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "Cargo.lock",
        "Cargo.toml",
        ".rs",
        ".md",
        ".gitignore",
    }
    apps = scoped_files("apps", manifests | {".svg", ".png"})
    dev = scoped_files(
        "tools",
        manifests
        | {
            ".sh",
            ".py",
            ".ps1",
            ".m",
            ".cpp",
            ".inc",
            ".txt",
            "zig-cxx",
            "zig-ar",
            "x86_64-w64-mingw32-dlltool",
        },
    )
    dev |= scoped_files("templates", manifests)
    dev |= scoped_files("tests", {".rs"}) | scoped_files("core/tests", {".rs"})
    dev |= scoped_files("docs", {".csv", ".md"})
    dev |= {
        ".github/workflows/native.yml",
        "README.md",
        "README.zh-CN.md",
        "CONTRIBUTING.md",
        ".gitignore",
        ".gitattributes",
    }
    if sdk & apps or sdk & dev or apps & dev:
        raise ValueError("source archives must not overwrite one another")
    for name in sdk | apps | dev:
        p = ROOT / name
        if not p.is_file() or p.resolve() != p:
            raise ValueError(f"missing or indirect source: {name}")
    return {k: sorted(v) for k, v in zip(LAYERS, (sdk, apps, dev), strict=True)}


def package(output: Path):
    sets = files()
    output.mkdir(parents=True, exist_ok=True)
    digests = []
    for label, names in sets.items():
        archive = output / f"WitchUI-{label}-{VERSION}.zip"
        temp = archive.with_suffix(".zip.tmp")
        with zipfile.ZipFile(temp, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for name in names:
                item = zipfile.ZipInfo(f"WitchUI/{name}")
                item.create_system = 3
                executable = name.endswith(".sh") or name in {
                    "tools/zig-cxx",
                    "tools/zig-ar",
                    "tools/x86_64-w64-mingw32-dlltool",
                }
                item.external_attr = (
                    stat.S_IFREG | (0o755 if executable else 0o644)
                ) << 16
                z.writestr(
                    item,
                    (ROOT / name).read_bytes(),
                    compress_type=zipfile.ZIP_DEFLATED,
                    compresslevel=9,
                )
        with zipfile.ZipFile(temp) as z:
            if z.testzip() is not None:
                raise ValueError(f"invalid archive {archive}")
        os.replace(temp, archive)
        digests.append(f"{sha256(archive.read_bytes()).hexdigest()}  {archive.name}")
        print(f"{label}  {len(names)} files  {archive.stat().st_size} bytes  {archive}")
    (output / "SHA256SUMS").write_text(
        "\n".join(digests) + "\n", encoding="ascii", newline="\n"
    )


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--out", type=Path, default=ROOT / "dist")
    package(ap.parse_args().out)

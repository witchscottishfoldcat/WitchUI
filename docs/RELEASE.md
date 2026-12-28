# Building and validating a WitchUI preview

[Downloads](https://github.com/witchscottishfoldcat/WitchUI/releases/tag/v0.9.0) · [CI workflow](../.github/workflows/native.yml) · [简体中文](RELEASE.zh-CN.md)

The repository has three independent Cargo workspaces. The root SDK contains `witchui` and `witchui-core`. The workspaces in `apps/` and `tools/` depend on the SDK. Neither add-on is a dependency of the other.

## Local checks

Run these from a full checkout using stable Rust, Python 3.11 or later and your platform's native compiler. The window smoke test requires a desktop session.

```sh
python3 tools/verify_release.py
python3 tools/check_consumers.py
cargo fmt --all --check
cargo clippy --locked --release --workspace --all-targets --all-features -- -D warnings
cargo test --locked --release --workspace --all-targets
cargo test --locked --release --workspace --all-targets --all-features
python3 tools/check_features.py
cargo test --locked --release --workspace --doc --all-features
cargo doc --locked --workspace --all-features --no-deps
python3 tools/check_workspaces.py
python3 tools/distribute.py
python3 tools/check_packages.py
cargo run --manifest-path tools/Cargo.toml --release --locked --bin native-smoke
```

The archive checks extract the SDK into a fresh directory, inspect Cargo metadata, build it with default and full features and build three external consumers. Two further installations verify Apps without DevTools and DevTools without Apps. The smoke application creates a native window, measures text, draws a frame, requests closure and checks that the close event arrives.

## CI and release assets

GitHub Actions runs on macOS and Windows for pushes, pull requests and manual dispatches. CI uses read-only repository permissions and saves SDK, add-on and review artifacts. Maintainers publish GitHub Releases separately.

1. Confirm that `release.toml`, both SDK manifests, workspace versions, template constraints, native ABI and download links agree.
2. Run the checks above, then verify the two CI jobs on the exact commit being tagged.
3. From a clean checkout of that commit, run `python3 tools/distribute.py`. The three ZIP files in `dist/` share only the identical `LICENSE` file under a common `WitchUI/` directory. Check each file against `dist/SHA256SUMS`.
4. Attach the three files and checksum manifest to the matching release. Verify the published downloads before announcing the release.

## License inventory

[dependencies.tsv](dependencies.tsv) records locked third-party versions, declared licenses and sources across optional features, platforms and build dependencies. Review Cargo.lock before running `python3 tools/verify_release.py --refresh`, then review the inventory diff. The ordinary check never rewrites the inventory.

Both local SDK crates have `publish = false` and reference the [MITNC-1.0 license](../LICENSE). GitHub source downloads do not publish packages to crates.io. The optional `--publication` check reports outstanding crate publishing requirements and does not upload anything.

## Performance checks

Use a 1× macOS display with the 1000 × 704 Desk window. Run screenshot capture separately. The comparison script builds and executes both source directories, so use a trusted checkout.

```sh
python3 tools/compare_desk.py ../ab-output --baseline ../WitchUI-0.8 --runs 10
tools/soak-probe.sh > ../mixed.log
python3 tools/soak_report.py ../mixed.log --csv ../mixed.csv --require-budget
```

The default soak runs for 1,800 seconds. The reporting tool rejects premature termination, invalid sampling intervals, counter resets and missing actions. The optional budget check requires the process lifetime peak to stay below 20 decimal MB. For historical data and measurement limits, see the [0.9 benchmarks](benchmarks/0.9/README.md).

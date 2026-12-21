# Contributing to WitchUI

For bugs, include the OS, Rust version, display scale, features, a minimal reproducer and expected behavior. Keep private user data and credentials out of reports.

Use a fresh branch and describe how to verify the change. Keep the SDK independent of Apps and DevTools. Add focused tests, run the [native checks](docs/RELEASE.md) and explain any changes to default dependencies or native ABI. Measure interactive changes on the same hardware and report the workload and build profile. Distinguish native runs from cross-compilation.

## Compatibility

Keep source compatibility within 0.9.x. Document breaking changes before the next minor series. The private host ABI is versioned separately. Rebuild the native host with the matching Rust code. Both published libraries support Rust 1.89 with the reviewed dependencies.

## Licensing

Unless explicitly stated otherwise, contributions intentionally submitted for inclusion in WitchUI are licensed under both MIT and Apache-2.0, giving recipients their choice of either license. Submit only material you have permission to license. For third-party material, document its origin, applicable terms and required notices before inclusion. The license copies distributed with each component must match the repository root.

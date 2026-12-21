# Only the instrumented canvas installs a synthetic input timer.
$ErrorActionPreference = "Stop"
$oldHarness = $env:WITCHUI_HARNESS
$oldProbe = $env:WUI_CANVAS_PROBE
Push-Location (Join-Path $PSScriptRoot "..")
try {
    $env:WITCHUI_HARNESS = (Resolve-Path tools/harness).Path
    $env:WUI_CANVAS_PROBE = "1"
    cargo run --manifest-path apps/Cargo.toml --release --locked --features vector,telemetry --bin canvas
    if ($LASTEXITCODE -ne 0) { throw "Canvas diagnostics failed with status $LASTEXITCODE" }
} finally {
    $env:WITCHUI_HARNESS = $oldHarness
    $env:WUI_CANVAS_PROBE = $oldProbe
    Pop-Location
}

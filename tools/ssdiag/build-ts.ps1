# Build the opt-in ThrottleStop transport into its own target tree so the
# default ssdiag.exe is never overwritten. The pinned ThrottleStop.sys is
# embedded in this build, so it is run exactly like the default binary:
#   ssdiag-ts.exe [normal ssdiag args]   (elevated)
# The binary choice selects the transport; there are no selector flags.
$ErrorActionPreference = "Stop"
Push-Location $PSScriptRoot
try {
    cargo build --release --features throttlestop --target-dir target/ts
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $src = Join-Path $PSScriptRoot "target/ts/release/ssdiag.exe"
    $dst = Join-Path $PSScriptRoot "target/ssdiag-ts.exe"
    Copy-Item $src $dst -Force
    Write-Host "built: $dst"
} finally {
    Pop-Location
}

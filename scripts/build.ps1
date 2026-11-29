$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $Root
cargo build --workspace --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# All automated tests except the desktop smoke test (`pnpm e2e`).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
pnpm test
if ($LASTEXITCODE) { exit $LASTEXITCODE }
if (-not (Test-Path apps/desktop/dist)) { pnpm --filter '@velora/desktop' build }
cargo test --workspace
exit $LASTEXITCODE

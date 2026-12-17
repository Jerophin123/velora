# Runs VELORA with hot reload.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
pnpm install
if ($LASTEXITCODE) { exit $LASTEXITCODE }
pnpm dev
exit $LASTEXITCODE

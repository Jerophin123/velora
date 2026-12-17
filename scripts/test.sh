#!/usr/bin/env bash
# All automated tests except the desktop smoke test (`pnpm e2e`).
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm test
[ -d apps/desktop/dist ] || pnpm --filter @velora/desktop build
cargo test --workspace

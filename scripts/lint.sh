#!/usr/bin/env bash
# Formatting, lints and types for both languages.
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm --filter @velora/desktop format:check
pnpm lint
pnpm typecheck
cargo fmt --all --check
node scripts/licences.mjs --check
# The Tauri build script needs the built interface to exist.
pnpm --filter @velora/desktop build
cargo clippy --workspace --all-targets --all-features -- -D warnings

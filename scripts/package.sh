#!/usr/bin/env bash
# Builds unsigned installers for the current platform into target/release/bundle.
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm tauri build

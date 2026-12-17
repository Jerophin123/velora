#!/usr/bin/env bash
# Builds the release executable without installers.
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm tauri build --no-bundle

#!/usr/bin/env bash
# Runs VELORA with hot reload.
set -euo pipefail
cd "$(dirname "$0")/.."
pnpm install
pnpm dev

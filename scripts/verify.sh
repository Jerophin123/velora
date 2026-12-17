#!/usr/bin/env bash
# Everything a change must pass. On Windows this also drives the built application.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/lint.sh
scripts/test.sh
scripts/build.sh
case "$(uname -s)" in
  MINGW* | MSYS*) pnpm e2e:build && pnpm e2e ;;
  *) echo 'Skipped the desktop smoke test: it needs Windows.' ;;
esac

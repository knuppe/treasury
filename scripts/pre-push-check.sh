#!/bin/bash
# The CI checks, on this machine, before a push (docs/development.md, "Before a push").
#
#   scripts/pre-push-check.sh          # quick (the pre-push hook): what fails the CI in seconds
#   scripts/pre-push-check.sh --full   # everything the CI runs: before pushing a release
#
# Quick: the whole `audit` job (approved dependencies, cargo deny, npm audit, third-party
# licenses), cargo fmt, prettier, lint and types. Full adds clippy (on macOS, and on Linux and
# Windows through Docker: scripts/cross-clippy.sh; SKIP_CROSS_CLIPPY=1 skips it), the workspace
# tests in UTC (the CI machines run in UTC), the generated TS types, the interface tests, the
# build and the end-to-end scenarios.
set -euo pipefail
root="$(git rev-parse --show-toplevel)"
cd "$root"
export PATH="$HOME/.cargo/bin:$PATH"
full=0
[ "${1:-}" = "--full" ] && full=1

step() { printf '\n== %s\n' "$1" >&2; }

if ! command -v cargo-deny >/dev/null 2>&1; then
  echo "cargo-deny is not installed (cargo install cargo-deny --locked)." >&2
  exit 1
fi

step "approved dependencies"
python3 -I scripts/deps-check.py
step "cargo deny"
cargo deny --log-level error check advisories bans sources licenses
step "npm audit (production dependencies)"
(cd apps/desktop && npm audit --omit=dev --audit-level=moderate)
step "third-party licenses"
python3 -I scripts/third-party-licenses.py --check
step "cargo fmt"
cargo fmt --all --check
step "prettier, lint and types"
(cd apps/desktop && npm run --silent format:check && npm run --silent lint && npm run --silent typecheck)

if [ "$full" = 1 ]; then
  step "clippy"
  cargo clippy --workspace --all-targets -- -D warnings
  # Code under cfg(target_os = ...) only warns on the other systems: CI's Linux clippy is the
  # first to see it unless it runs here too.
  if [ "${SKIP_CROSS_CLIPPY:-0}" != 1 ]; then
    scripts/cross-clippy.sh
  fi
  step "workspace tests (UTC)"
  TZ=UTC cargo test --workspace -q
  step "generated TS types"
  git diff --exit-code -- apps/desktop/src/api/generated
  step "interface tests (UTC) and build"
  (cd apps/desktop && TZ=UTC npx vitest run && npx vite build)
  step "end-to-end (Chromium)"
  # Without Playwright's own Chromium, the installed Chrome (playwright.config.ts).
  chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
  if [ -z "${PW_CHROMIUM:-}" ] && [ -x "$chrome" ]; then export PW_CHROMIUM="$chrome"; fi
  # Port 1420 is often taken by the dev server already open (or an editor forwarding it): the
  # scenarios then run on a free port (E2E_UI_PORT, playwright.config.ts).
  if [ -z "${E2E_UI_PORT:-}" ]; then
    E2E_UI_PORT="$(python3 -I -c '
import socket

def free(port):
    for family, host in ((socket.AF_INET, "127.0.0.1"), (socket.AF_INET6, "::1")):
        try:
            with socket.socket(family) as s:
                s.bind((host, port))
        except OSError as e:
            if family == socket.AF_INET6 and e.errno in (97, 47, 99, 49):
                continue  # no IPv6 loopback on this machine
            return False
    return True

# 1421 is the HMR port of `tauri dev` (vite.config.ts): the fallbacks start at 1430.
print(next(p for p in [1420, *range(1430, 1460)] if free(p)))
')"
    [ "$E2E_UI_PORT" != 1420 ] && echo "port 1420 is busy: the interface runs on $E2E_UI_PORT" >&2
    export E2E_UI_PORT
  fi
  (cd apps/desktop && npm run e2e -- --trace off)
fi
printf '\nAll checks passed.\n' >&2

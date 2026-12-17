#!/bin/sh
# Gate for every change: UI/code guards, formatting, clippy, workspace tests, MSRV and dependency
# policy (licences, advisories, sources). CI runs the same checks.
set -eu
cd "$(dirname "$0")/.."
./scripts/ui-check.sh
python3 -I scripts/check-msrv.py
if ! command -v cargo-deny >/dev/null 2>&1; then
  echo 'cargo-deny is required: cargo install cargo-deny --locked' >&2
  exit 1
fi
cargo deny check

#!/usr/bin/env bash
# Format and clippy, without tests. The workflow "Check" and the quick check before a merge both
# call this script, so they cannot disagree. Both checks run, even if the first one fails.
set -uo pipefail
cd "$(dirname "$0")/.."
status=0
cargo fmt --all --check || status=1
cargo clippy --locked --all-targets -- -D warnings || status=1
exit "$status"

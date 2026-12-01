#!/usr/bin/env bash
# Before the agent says it is done: if Rust files changed, clippy and the tests must pass.
# The full gate (`cargo xtask ci`) stays a once-per-milestone step; this is the cheap check.
set -uo pipefail
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0

if git diff --quiet HEAD -- '*.rs' 'Cargo.toml' 'Cargo.lock' 2>/dev/null \
  && [ -z "$(git ls-files --others --exclude-standard -- '*.rs')" ]; then
  exit 0
fi

if ! output=$(cargo clippy --workspace --all-targets --message-format=short --color=never -q -- -D warnings 2>&1); then
  printf 'clippy failed:\n%s\n' "$(printf '%s\n' "$output" | tail -40)" >&2
  exit 2
fi
if ! output=$(cargo nextest run --workspace --color=never 2>&1); then
  printf 'tests failed:\n%s\n' "$(printf '%s\n' "$output" | tail -40)" >&2
  exit 2
fi
exit 0

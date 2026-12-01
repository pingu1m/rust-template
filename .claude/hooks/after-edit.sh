#!/usr/bin/env bash
# After every edit: format, then type-check the workspace. Exit 2 sends the errors back to the agent.
set -uo pipefail
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0

cargo fmt --all >/dev/null 2>&1

if ! output=$(cargo check --workspace --all-targets --message-format=short --color=never -q 2>&1); then
  printf '%s\n' "$output" | tail -40 >&2
  exit 2
fi
exit 0

#!/usr/bin/env bash
# After every edit: format, then type-check the workspace. Exit 2 sends the errors back to the agent.
set -uo pipefail
input=$(cat)
# The session's own tree: `cwd` follows the agent into a worktree, CLAUDE_PROJECT_DIR stays put.
dir=$(printf '%s' "$input" | sed -n 's/.*"cwd" *: *"\([^"]*\)".*/\1/p')
root=$(git -C "${dir:-${CLAUDE_PROJECT_DIR:-.}}" rev-parse --show-toplevel 2>/dev/null) || exit 0
cd "$root" || exit 0

cargo fmt --all >/dev/null 2>&1

if ! output=$(cargo check --workspace --all-targets --message-format=short --color=never -q 2>&1); then
  printf '%s\n' "$output" | tail -40 >&2
  exit 2
fi
exit 0

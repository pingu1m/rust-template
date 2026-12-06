#!/usr/bin/env bash
# Before the agent says it is done: if Rust files changed, `cargo xtask fast` (clippy, the tests,
# cargo shear) must pass. The full gate (`cargo xtask ci`) stays a once-per-milestone step.
# After three blocks in a row in one session it lets the agent stop, so a gate it can't fix ends
# in a handoff instead of a loop.
set -uo pipefail
input=$(cat)
# The session's own tree: `cwd` follows the agent into a worktree, CLAUDE_PROJECT_DIR stays put.
dir=$(printf '%s' "$input" | sed -n 's/.*"cwd" *: *"\([^"]*\)".*/\1/p')
root=$(git -C "${dir:-${CLAUDE_PROJECT_DIR:-.}}" rev-parse --show-toplevel 2>/dev/null) || exit 0
cd "$root" || exit 0
session=$(printf '%s' "$input" | sed -n 's/.*"session_id" *: *"\([^"]*\)".*/\1/p' | tr -cd 'A-Za-z0-9_-')
blocks_file="${TMPDIR:-/tmp}/claude-before-stop-${session:-unknown}"

if git diff --quiet HEAD -- '*.rs' 'Cargo.toml' 'Cargo.lock' 2>/dev/null \
  && [ -z "$(git ls-files --others --exclude-standard -- '*.rs')" ]; then
  rm -f "$blocks_file"
  exit 0
fi

if output=$(cargo xtask fast 2>&1); then
  rm -f "$blocks_file"
  exit 0
fi
blocks=$(( $(cat "$blocks_file" 2>/dev/null || echo 0) + 1 ))
if [ "$blocks" -ge 3 ]; then
  rm -f "$blocks_file"
  echo "Gate still red after 3 tries. Write the handoff in the plan and stop." >&2
  exit 0
fi
echo "$blocks" > "$blocks_file"
printf 'cargo xtask fast failed:\n%s\n' "$(printf '%s\n' "$output" | tail -40)" >&2
exit 2

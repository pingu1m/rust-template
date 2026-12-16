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

# Check the final working tree against HEAD, including staged edits and new files.
# NUL delimiters keep a filename containing a newline from matching two rules.
run_fast=false
missing=""
while IFS= read -r -d '' path; do
  case "$path" in
    *.rs|Cargo.toml|*/Cargo.toml|Cargo.lock) run_fast=true ;;
  esac
  case "$path" in
    migrations/*.sql|crates/store-pg/src/*.rs|crates/domain/src/upcasting.rs) guide=docs/persistence.md ;;
    crates/http-api/src/telemetry.rs) guide=docs/operations.md ;;
    contracts/api/*.openapi.json) guide=docs/persistence.md ;;
    ops/slo.yaml) guide=docs/slo.md ;;
    Dockerfile) guide=docs/release.md ;;
    scripts/dev/*|justfile|justfile.jinja) guide=docs/dev-flow.md ;;
    *) continue ;;
  esac
  case " $missing " in *" $guide "*) continue ;; esac
  if [ -s "$guide" ] && [ ! -L "$guide" ]; then
    if git diff --no-ext-diff --no-color -w --ignore-blank-lines HEAD -- "$guide" |
      grep '^@@' >/dev/null ||
      [ -n "$(git ls-files --others --exclude-standard -- "$guide")" ]; then
      continue
    fi
  fi
  missing="$missing $guide"
done < <(
  git diff --no-renames --name-only -z HEAD -- 2>/dev/null
  git ls-files --others --exclude-standard -z
)

docs_message="Use /update-docs to update:$missing"
failure=""
if "$run_fast" && ! output=$(cargo xtask fast 2>&1); then
  failure=$(printf 'cargo xtask fast failed:\n%s\n' "$(printf '%s\n' "$output" | tail -40)")
fi
if [ -n "$missing" ]; then
  failure="${failure:+$failure$'\n'}$docs_message"
fi
if [ -z "$failure" ]; then
  rm -f "$blocks_file"
  exit 0
fi
blocks=$(( $(cat "$blocks_file" 2>/dev/null || echo 0) + 1 ))
if [ "$blocks" -ge 3 ]; then
  rm -f "$blocks_file"
  [ -z "$missing" ] || printf '%s\n' "$docs_message" >&2
  echo "Gate still red after 3 tries. Write the handoff in the plan and stop." >&2
  exit 0
fi
echo "$blocks" > "$blocks_file"
printf '%s\n' "$failure" >&2
exit 2

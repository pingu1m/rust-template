#!/usr/bin/env bash
# Before any shell command: refuse ways of skipping git hooks. A failing hook means the change is
# not ready; fix it. CI runs the same checks, so skipping only moves the failure later.
set -uo pipefail
command=$(cat)
skip_patterns=(
  '--no-verify'
  'commit[^|;&]* -[a-zA-Z]*n[a-zA-Z]*( |$|")'
  'core\.hooksPath'
  '(^|[^A-Za-z_])(HUSKY|LEFTHOOK|SKIP|PREK_SKIP|PRE_COMMIT_ALLOW_NO_CONFIG|OVERCOMMIT_DISABLE)='
  '\.git/hooks'
)
for pattern in "${skip_patterns[@]}"; do
  if printf '%s' "$command" | grep -Eq -- "$pattern"; then
    echo "Blocked: this command skips or changes git hooks ($pattern). Fix what the hook reports instead; never skip it." >&2
    exit 2
  fi
done
exit 0

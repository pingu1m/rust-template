#!/usr/bin/env bash
# Runs a Lean file of `#print axioms` lines and fails if any theorem depends on anything beyond
# Lean's standard axioms (propext, Classical.choice, Quot.sound), for example `sorryAx`.
set -euo pipefail
output="$(lake env lean "$1")"
printf '%s\n' "$output"
bad="$(printf '%s\n' "$output" | grep -oE 'axioms: \[[^]]*\]' | tr -d '[]' | sed 's/axioms: //' | tr ',' '\n' \
  | sed 's/ //g' | grep -vE '^(propext|Classical\.choice|Quot\.sound)$' | grep -v '^$' || true)"
if [ -n "$bad" ]; then
  echo "non-standard axioms: $bad" >&2
  exit 1
fi
echo "axioms: standard only"

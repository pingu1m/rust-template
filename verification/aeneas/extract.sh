#!/usr/bin/env bash
# Translates the shipped rules in crates/domain to Lean with Charon and Aeneas, writing
# LedgerProofs/Domain.lean. CI runs this and fails if the committed file differs, so the proofs
# always concern the current Rust code.
#
# `extract.sh --check` leaves the committed file alone and fails if the translation differs from it,
# ignoring the `Source:` comments (they carry line numbers that shift with harmless edits). On a
# difference it writes the new translation to `Domain.generated.lean` next to this script (ignored
# by git), which CI uploads, so someone without a local Aeneas can commit it.
#
# The Rust items to translate are listed in `extract-items.txt`, one path per line; a new domain
# lists its own `decide` and `evolve` rules there (docs/repository-setup.md).
#
# Needs AENEAS_DIR pointing at an unpacked aeneas release (it contains `charon`, `aeneas` and the
# `rust-toolchain` file whose nightly Charon needs, with the rustc-dev component).
set -euo pipefail
: "${AENEAS_DIR:?set AENEAS_DIR to an unpacked aeneas release}"
here="$(cd "$(dirname "$0")" && pwd)"
crate="$here/../../crates/domain"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Extract only the rules; `replay` (try_fold over a generic iterator) is not supported.
start_from=()
while IFS= read -r item; do
  case "$item" in '' | '#'*) continue ;; esac
  start_from+=(--start-from "$item")
done < "$here/extract-items.txt"
if [ "${#start_from[@]}" -eq 0 ]; then
  echo "extract-items.txt lists no Rust item to translate" >&2
  exit 1
fi
(cd "$crate" && "$AENEAS_DIR/charon" cargo --preset=aeneas "${start_from[@]}" \
  --dest-file "$work/domain.llbc")
"$AENEAS_DIR/aeneas" -backend lean "$work/domain.llbc" -dest "$work/out"
if [ "${1:-}" = "--check" ]; then
  if diff <(grep -v 'Source:' "$here/LedgerProofs/Domain.lean") <(grep -v 'Source:' "$work/out/Domain.lean"); then
    echo "LedgerProofs/Domain.lean matches the shipped Rust"
  else
    cp "$work/out/Domain.lean" "$here/Domain.generated.lean"
    echo "LedgerProofs/Domain.lean is stale: run verification/aeneas/extract.sh, or commit the" >&2
    echo "translation CI uploaded (Domain.generated.lean) as LedgerProofs/Domain.lean, and re-check the proofs" >&2
    exit 1
  fi
else
  cp "$work/out/Domain.lean" "$here/LedgerProofs/Domain.lean"
  echo "wrote LedgerProofs/Domain.lean"
fi

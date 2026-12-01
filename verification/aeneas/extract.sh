#!/usr/bin/env bash
# Translates the shipped rules in crates/domain to Lean with Charon and Aeneas, writing
# LedgerProofs/Domain.lean. CI runs this and fails if the committed file differs, so the proofs
# always concern the current Rust code.
#
# `extract.sh --check` writes nothing and fails if the translation differs from the committed file,
# ignoring the `Source:` comments (they carry line numbers that shift with harmless edits).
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
(cd "$crate" && "$AENEAS_DIR/charon" cargo --preset=aeneas \
  --start-from 'domain::account::decide_status' \
  --start-from 'domain::account::evolve_status' \
  --dest-file "$work/domain.llbc")
"$AENEAS_DIR/aeneas" -backend lean "$work/domain.llbc" -dest "$work/out"
if [ "${1:-}" = "--check" ]; then
  if diff <(grep -v 'Source:' "$here/LedgerProofs/Domain.lean") <(grep -v 'Source:' "$work/out/Domain.lean"); then
    echo "LedgerProofs/Domain.lean matches the shipped Rust"
  else
    echo "LedgerProofs/Domain.lean is stale: run verification/aeneas/extract.sh and re-check the proofs" >&2
    exit 1
  fi
else
  cp "$work/out/Domain.lean" "$here/LedgerProofs/Domain.lean"
  echo "wrote LedgerProofs/Domain.lean"
fi

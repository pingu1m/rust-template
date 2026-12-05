#!/usr/bin/env bash
# Spec mutation for the Lean model: are the theorems strong enough to notice a wrong model?
#
# Each mutation below is a small, deliberate break of one rule in `specs/ledger.md`, applied to a
# scratch copy of `lean-model/LedgerModel/Model.lean`. The mutated model must still compile, and
# then at least one theorem in `Proofs.lean` must fail to prove. A mutant whose proofs all still
# build has survived: the theorems allow a model that breaks the spec. The script fails on any
# survivor, on a mutation whose text is not found exactly once, and on a mutant that does not
# compile (a syntax slip would otherwise count as killed).
#
# Run from anywhere: verification/spec-mutants.sh (needs `lake` on PATH).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
survivors=0

# mutate <name> <spec rule it breaks> <exact text in Model.lean> <replacement>
mutate() {
  local name="$1" rule="$2" from="$3" to="$4"
  local copy="$work/$name"
  rm -rf "$copy"
  mkdir -p "$copy"
  (cd "$here/lean-model" && tar --exclude=.lake -cf - .) | (cd "$copy" && tar -xf -)
  local model="$copy/LedgerModel/Model.lean"
  local count
  count="$(FROM="$from" perl -0ne 'my $n = () = /\Q$ENV{FROM}\E/g; print $n' "$model")"
  if [ "$count" != 1 ]; then
    echo "$name: expected the mutation text once in Model.lean, found it $count times" >&2
    exit 1
  fi
  FROM="$from" TO="$to" perl -0pi -e 's/\Q$ENV{FROM}\E/$ENV{TO}/' "$model"
  if ! (cd "$copy" && lake build LedgerModel.Model >"$copy/model.log" 2>&1); then
    cat "$copy/model.log" >&2
    echo "$name: the mutated model does not compile, so it proves nothing" >&2
    exit 1
  fi
  if (cd "$copy" && lake build LedgerModel.Proofs >"$copy/proofs.log" 2>&1); then
    echo "SURVIVED $name: every theorem still proves a model where $rule is broken" >&2
    survivors=$((survivors + 1))
  else
    echo "killed   $name ($rule)"
  fi
}

mutate withdraw-one-over-balance \
  "withdraw needs N <= balance" \
  'else if amount > balance then .rejected "insufficient-funds"' \
  'else if amount > balance + 1 then .rejected "insufficient-funds"'

mutate close-with-money-left \
  "close needs balance = 0" \
  'if balance = 0 then .accepted (.closed id) else .rejected "non-zero-balance"' \
  '.accepted (.closed id)'

mutate deposit-adds-one-more \
  "deposit: balance += N" \
  'some (.opened (balance + amount)) else none' \
  'some (.opened (balance + amount + 1)) else none'

mutate closed-accepts-deposits \
  "nothing is recorded after closed" \
  '| .closed, _ => .rejected "account-closed"' \
  '| .closed, ⟨id, .deposit amount⟩ => .accepted (.deposited id amount)
  | .closed, _ => .rejected "account-closed"'

mutate zero-deposit-accepted \
  "deposit needs N > 0" \
  'if amount = 0 then .rejected "zero-amount"
    else if balance + amount > maxAmount' \
  'if False then .rejected "zero-amount"
    else if balance + amount > maxAmount'

if [ "$survivors" -ne 0 ]; then
  echo "$survivors spec mutant(s) survived: add the missing theorem the spec states" >&2
  exit 1
fi
echo "every spec mutant was killed"

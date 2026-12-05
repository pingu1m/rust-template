#!/usr/bin/env bash
# Spec mutation for the Lean model: are the theorems strong enough to notice a wrong model?
#
# Each mutation below is a small, deliberate break of one rule in `specs/ledger.md`, applied to a
# scratch copy of `lean-model/LedgerModel/Model.lean`. The mutated model must still compile, and
# then at least one theorem in `Proofs.lean` must fail to prove. A mutant whose proofs all still
# build has survived: the theorems allow a model that breaks the spec. The script fails on any
# survivor, on a mutation whose text is not found exactly once, and on a mutant that does not
# compile (a syntax slip would otherwise count as killed). The comment above each mutant names an
# input that makes a theorem's statement false, so it dies because the theorem is false, not
# because a proof script broke.
#
# Run from anywhere: verification/spec-mutants.sh (needs `lake` on PATH).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
survivors=0

# mutate <name> <spec invariant or contract row it breaks> <exact text in Model.lean> <replacement>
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

# withdraw_conserves and accepted_events_apply fail on balance 0, withdraw 1.
mutate withdraw-one-over-balance \
  "withdraw needs N <= balance" \
  'else if amount > balance then .rejected "insufficient-funds"' \
  'else if amount > balance + 1 then .rejected "insufficient-funds"'

# decide_matches_the_spec fails on balance 10, withdraw 10.
mutate refuse-full-withdrawal \
  "withdraw is allowed when N <= balance" \
  'else if amount > balance then .rejected "insufficient-funds"' \
  'else if amount ≥ balance then .rejected "insufficient-funds"'

# accepted_events_apply fails on balance 1, close.
mutate close-with-money-left \
  "close needs balance = 0" \
  'if balance = 0 then .accepted (.closed id) else .rejected "non-zero-balance"' \
  '.accepted (.closed id)'

# deposit_conserves fails on balance 0, deposit 1.
mutate deposit-adds-one-more \
  "deposit-conserves" \
  'some (.opened (balance + amount)) else none' \
  'some (.opened (balance + amount + 1)) else none'

# decide_matches_the_spec fails on balance 2^64 - 2, deposit 1.
mutate refuse-deposit-to-the-cap \
  "deposit is allowed when balance + N <= 2^64 - 1" \
  'else if balance + amount > maxAmount then .rejected "balance-overflow"' \
  'else if balance + amount ≥ maxAmount then .rejected "balance-overflow"'

# decide_matches_the_spec fails on balance 2^64 - 1, deposit 1.
mutate cap-one-too-high \
  "deposit is allowed when balance + N <= 2^64 - 1" \
  'def maxAmount : Nat := 2 ^ 64 - 1' \
  'def maxAmount : Nat := 2 ^ 64'

# accepted_events_apply and decide_matches_the_spec fail on a closed account, deposit 1.
mutate closed-accepts-deposits \
  "closed-is-final" \
  '| .closed, _ => .rejected "account-closed"' \
  '| .closed, ⟨id, .deposit amount⟩ => .accepted (.deposited id amount)
  | .closed, _ => .rejected "account-closed"'

# closed_is_final fails on a closed account and any deposit event.
mutate closed-applies-deposits \
  "closed-is-final" \
  '  | _, _ => none' \
  '  | .closed, .deposited _ _ => some .closed
  | _, _ => none'

# zero_amount_is_rejected and decide_matches_the_spec fail on balance 0, deposit 0.
mutate zero-deposit-accepted \
  "deposit needs N > 0" \
  'if amount = 0 then .rejected "zero-amount"
    else if balance + amount > maxAmount' \
  'if False then .rejected "zero-amount"
    else if balance + amount > maxAmount'

# decide_matches_the_spec fails on balance 0, withdraw 0.
mutate wrong-zero-amount-code \
  "error-codes (withdraw 0 is zero-amount)" \
  'if amount = 0 then .rejected "zero-amount"
    else if amount > balance' \
  'if amount = 0 then .rejected "insufficient-funds"
    else if amount > balance'

# decide_matches_the_spec fails on an unopened account, deposit 1.
mutate swap-not-open-code \
  "error-codes (a command before open is not-open)" \
  '| .unopened, _ => .rejected "not-open"' \
  '| .unopened, _ => .rejected "account-closed"'

# decide_matches_the_spec fails on a closed account, open.
mutate swap-account-closed-code \
  "error-codes (a command after close is account-closed)" \
  '| .closed, _ => .rejected "account-closed"' \
  '| .closed, _ => .rejected "not-open"'

# decide_matches_the_spec fails on balance 0, open.
mutate swap-already-open-code \
  "error-codes (open on an open account is already-open)" \
  '.rejected "already-open"' \
  '.rejected "account-closed"'

# decide_matches_the_spec fails on balance 2^64 - 1, deposit 1.
mutate swap-balance-overflow-code \
  "error-codes (a deposit past 2^64 - 1 is balance-overflow)" \
  '.rejected "balance-overflow"' \
  '.rejected "insufficient-funds"'

# decide_matches_the_spec fails on balance 0, withdraw 1.
mutate swap-insufficient-funds-code \
  "error-codes (a withdrawal past the balance is insufficient-funds)" \
  '.rejected "insufficient-funds"' \
  '.rejected "non-zero-balance"'

# decide_matches_the_spec fails on balance 1, close.
mutate swap-non-zero-balance-code \
  "error-codes (close with money left is non-zero-balance)" \
  '.rejected "non-zero-balance"' \
  '.rejected "insufficient-funds"'

if [ "$survivors" -ne 0 ]; then
  echo "$survivors spec mutant(s) survived: add the missing theorem the spec states" >&2
  exit 1
fi
echo "every spec mutant was killed"

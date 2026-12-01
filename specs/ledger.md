# Spec package: ledger

- **Owner:** @pingu1m
- **Status:** approved
- **Version:** 1 (2026-12-01)
- **Implemented by:** `crates/domain`

This is the human-approved meaning of the ledger. Agents implement and prove against it; they never
change it. A change here is a **semantic change** and needs the owner's review.

## Contract

An account is `Unopened`, `Open { balance }` or `Closed`. Commands carry strictly increasing ids.

| Command | Allowed when | Effect | Rejected with |
|---|---|---|---|
| `open` | unopened | becomes open with balance 0 | `already-open`, `account-closed` |
| `deposit N` | open, N > 0, balance + N fits in u64 | balance += N | `not-open`, `zero-amount`, `balance-overflow`, `account-closed` |
| `withdraw N` | open, N > 0, N ≤ balance | balance −= N | `not-open`, `zero-amount`, `insufficient-funds`, `account-closed` |
| `close` | open, balance = 0 | becomes closed | `not-open`, `non-zero-balance`, `account-closed` |

A command whose id is not newer than the last accepted one is a **no-op** (safe retry).
A rejected command records nothing.

## Invariants and the evidence for each

| Id | Invariant | Evidence |
|---|---|---|
| `conservation` | balance = accepted deposits − accepted withdrawals, never below zero | property `balance_is_deposits_minus_withdrawals` |
| `withdraw-conserves` | an accepted withdrawal lowers the balance by exactly N | Kani `withdraw_conserves_value` (all inputs) |
| `deposit-conserves` | an accepted deposit raises the balance by exactly N | Kani `deposit_conserves_value` (all inputs) |
| `replay-matches` | replaying the stored events reproduces the live state | property `replaying_the_log_reproduces_the_state` |
| `idempotent-retry` | re-sending processed commands changes nothing | property `retrying_every_command_is_a_no_op` |
| `closed-is-final` | nothing is recorded after `closed` | property `nothing_follows_a_close` |
| `error-codes` | rejection codes are stable | contract `contracts/ledger/basic.scenario` |

## Examples and counterexamples

The executable examples are in `contracts/ledger/basic.scenario`. Counterexamples that must stay
rejected: withdrawing more than the balance, closing with money left, any change after close,
zero-amount moves.

## Assumptions

- Amounts are whole minor units in `u64`; currencies and rounding are out of scope.
- One account per event stream; concurrency is handled by the store's optimistic length check
  (`app::EventStore::append`).
- The Kani harnesses cover single commands from any open state; sequences are covered by property
  tests (sampled, not proved).

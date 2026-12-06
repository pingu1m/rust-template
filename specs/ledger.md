# Spec package: ledger

- **Owner:** @pingu1m
- **Status:** approved
- **Version:** 3 (2026-12-05): the rejection and retry rules are also stated as EARS requirement
  rows; no meaning changed. Version 2 (2026-12-01): retries are recognized by exact command id,
  not by id order
- **Implemented by:** `crates/domain`

This is the human-approved meaning of the ledger. Agents implement and prove against it; they never
change it. A change here is a **semantic change** and needs the owner's review.

## Contract

An account is `Unopened`, `Open { balance }` or `Closed`. Every command carries a client-chosen id,
used as an idempotency key; ids are unique per account but need not arrive in order.

| Command | Allowed when | Effect | Rejected with |
|---|---|---|---|
| `open` | unopened | becomes open with balance 0 | `already-open`, `account-closed` |
| `deposit N` | open, N > 0, balance + N fits in u64 | balance += N | `not-open`, `zero-amount`, `balance-overflow`, `account-closed` |
| `withdraw N` | open, N > 0, N ≤ balance | balance −= N | `not-open`, `zero-amount`, `insufficient-funds`, `account-closed` |
| `close` | open, balance = 0 | becomes closed | `not-open`, `non-zero-balance`, `account-closed` |

A command whose id already produced events is a **no-op** (safe retry). A rejected command records
nothing, so retrying it decides again.

**Why version 2:** version 1 treated any id lower than the last accepted one as already processed.
The shell's concurrency simulation showed that two clients racing could then lose a command
silently: one client's lower id lands after the other's higher id and is reported as a no-op
although it was never applied.

## Requirements

The contract table above in EARS form, one behavior per row, for the rules an implementer most
often gets wrong.

| Id | Requirement (EARS) | Evidence |
|---|---|---|
| `R1` | IF a `withdraw N` asks for more than the balance THEN THE SYSTEM SHALL reject it with `insufficient-funds`, naming the balance and the requested amount | test `withdrawing_more_than_the_balance_is_rejected` |
| `R2` | WHEN a command arrives whose id already produced events THE SYSTEM SHALL decide it as a no-op with no new events | test `an_applied_command_id_is_a_no_op` |
| `R3` | IF a command is rejected THEN THE SYSTEM SHALL append no event to the stored history | test `a_rejected_command_appends_nothing` |
| `R4` | WHILE the account is closed, WHEN a deposit arrives THE SYSTEM SHALL reject it with `account-closed` | test `a_closed_account_rejects_everything` |

## Invariants and the evidence for each

| Id | Invariant | Evidence |
|---|---|---|
| `conservation` | balance = accepted deposits − accepted withdrawals, never below zero | property `balance_is_deposits_minus_withdrawals` |
| `withdraw-conserves` | an accepted withdrawal lowers the balance by exactly N | Kani `withdraw_conserves_value` (all inputs) |
| `deposit-conserves` | an accepted deposit raises the balance by exactly N | Kani `deposit_conserves_value` (all inputs) |
| `replay-matches` | replaying the stored events reproduces the live state | property `replaying_the_log_reproduces_the_state` |
| `idempotent-retry` | re-sending a command that produced events changes nothing | property `retrying_an_applied_command_is_a_no_op` |
| `no-lost-commands` | under any interleaving of concurrent clients, every command reported applied is stored exactly once and the history replays | simulation `concurrent_clients_never_lose_or_duplicate_commands` |
| `decide-matches-spec` | for every status and command, the outcome is exactly the one in the contract table | Kani `decide_matches_the_spec` (all inputs) |
| `model-agreement` | the Rust rules agree with the Lean reference model of this spec on generated command sequences | Lean differential test `rust_core_agrees_with_the_lean_model` |
| `accepted-events-replay` | every event the rules accept can be applied | Kani `accepted_events_always_replay` (all inputs) |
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
- The Kani harnesses prove the rules on `Status` (`decide_status`, `evolve_status`) for every
  input. The applied-ids bookkeeping and command sequences are covered by property tests and the
  concurrency simulation (sampled, not proved): symbolic collections make model checking time out.
- The set of applied ids grows with the account's history; bounding it (for example, a retry
  window) would be a future spec change.

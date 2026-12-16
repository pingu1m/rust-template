---
name: decider-core
description: Add a new domain, aggregate or command to the pure core in the decider shape (state enum, newtypes, command and event enums, decide/evolve/replay, stable error codes) together with its spec rows, property tests, Kani harness and contract scenario. Use when adding business logic to crates/domain or starting a new domain from this template.
---

# decider-core

The core is checked by machines, not by reading. Keep every change in this shape so the checks keep
working. The why is in `docs/functional-patterns.md`; the worked example is the ledger in
`crates/domain`.

## 0. Model before code

For a new domain or workflow, follow `docs/domain-modeling.md`: write the domain as text (AND =
struct, OR = enum), cut it into slices (command, view, automation, translation), and check every
field has an origin and a destination. Make illegal states unrepresentable, but keep *unwanted*
states that the outside world can produce representable and resolve them in rules. No effect
libraries, typestate for aggregate state, or `Deserialize` on domain types.

## 1. Spec first (a human approves this part)

New behavior starts as a spec change, not code.

1. Add or change rows in `specs/<domain>.md`: the contract table, and one invariant row per law in
   the table with an `Evidence` column. Each row names the test or harness that will check it, in
   backticks. `cargo xtask spec-evidence` fails until those exist.
2. Add or change scenarios in `contracts/<domain>/*.scenario`.
3. These edits need the owner's approval (the session asks; CODEOWNERS enforces it on the PR). Mark
   the PR **new behavior**.

Every domain here is **event-sourced** (required; this template is not for CRUD). The spec must
include a `replay-matches` invariant or `cargo xtask spec-evidence` fails.

## 2. Types

- **State:** one enum, one variant per lifecycle stage; data lives only in the variants where it is
  valid (`Open { balance }`, never `closed: bool` plus `balance`).
- **Values:** a newtype for every id and quantity, with private fields and checked operations
  returning `Option` or `Result`. Raw arithmetic and indexing are denied in this crate.
- **Commands and events:** enums. Every event carries the id of the command that caused it.
- **Errors:** one enum with a stable `code()` per variant. Add codes; never rename or reuse one.

## 3. Functions

- `decide(&State, Command) -> Result<Vec<Event>, Error>`: total; match every `(state, command)` pair
  explicitly (no `_`); an already-processed command id returns no events.
- `evolve(State, &Event) -> Result<State, ReplayError>`: an impossible event is an error, never
  ignored.
- `replay(events)`: `try_fold` over `evolve`.
- Time, randomness, ids, rates and permissions come in as arguments. The crate is `no_std`; you
  cannot read them here, and should not try to work around that.
- Effects other than storing events: return them as data (a closed `Effect` enum) for the shell in
  `crates/app` to perform.

## 4. Evidence (what `spec-evidence` will look for)

- **Unit tests** in the same file for each rejection path.
- **Properties** in `crates/domain/tests/it/properties.rs`, always including:
  - replay of the produced log equals the live state;
  - re-sending processed commands changes nothing;
  - each conservation or bound law from the spec.
- **Kani harness** in `src/proofs.rs` for each per-command law over the small copyable state, with
  a `kani::any` input, `kani::cover!` for both the accepted and the rejected path (none ruled out
  by your own `kani::assume`), and `#[kani::unwind(..)]` above every loop, string compares
  included. Kani is for rules that prove in seconds: never over a list of events or a state holding
  `String`s; prove the rule, test the fold. A harness over two minutes in CI is narrowed or parked
  (`docs/deeper-verification.md`, "Writing a harness"); a parked one is not evidence.
- **Contract scenarios** exercising each error code.

## 5. Check

```bash
cargo nextest run -p domain
cargo xtask ci
cargo xtask kani         # if Kani is installed; CI runs it
```

Never weaken a spec row, scenario, property or harness to make a change pass. If a law is wrong,
that is a spec change for a human.

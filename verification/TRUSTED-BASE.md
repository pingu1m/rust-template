# What each proof trusts

A proof holds only under its trusted base: the statement, the model of the world, the checker and
the translation. Report every result as "proved X about Y, trusting Z" and never as "verified".
Human-owned (CODEOWNERS and the agent's ask list): this file, everything in `verification/`, and
`crates/domain/src/proofs.rs`. When a proof, its harness or what it is checked against changes,
update its row here in the same PR.

## Kani harnesses (`crates/domain/src/proofs.rs`, CI job `kani`)

| What is proved | About what | What it trusts | What it does not cover |
|---|---|---|---|
| `checked_add_contract`, `checked_sub_contract`: `Amount::checked_add` and `checked_sub` meet their `kani::ensures` contracts for every pair of `u64` amounts | Shipped code: `Amount` in `crates/domain/src/money.rs` | Kani's rustc frontend and the CBMC solver; the contract text on `Amount` | Callers of `Amount` other than the harnesses below |
| `decide_matches_the_spec`: `decide_status` returns exactly what the reference `expected` returns, for every `Status` and every `Command` | Shipped code: `decide_status` | Kani and CBMC; the reference `expected`, written by hand from the table in `specs/ledger.md` (if it is wrong, the code is proved equal to a wrong rule); the generators `any_status` and `any_command`; unwind bound 20 for comparing error-code strings | `decide` on `Account` (the applied-ids check); error messages other than the code |
| `accepted_events_always_replay`: every event `decide_status` accepts, `evolve_status` applies | Shipped code: `decide_status`, `evolve_status` | Kani and CBMC; the generators | `evolve` on `Account`; replaying a stored history |
| `withdraw_conserves_value`, `deposit_conserves_value`: one accepted withdrawal or deposit changes the balance by exactly the amount | Shipped code: `decide_status`, `evolve_status` | Kani and CBMC; `stub_verified` replaces the bodies of `checked_sub` and `checked_add` with their proved contracts; Kani's unstable `-Z function-contracts -Z stubbing` | Sequences of commands; conservation over a whole history (property test `balance_is_deposits_minus_withdrawals`) |

Not covered by any Kani harness: the applied-ids bookkeeping (`Applied`, a `BTreeSet`; symbolic
collections make Kani time out), `replay`, the shell (`app`, `store-pg`, `http-api`, `cli`),
PostgreSQL, HTTP, JSON serialization, and concurrency: Kani models one thread and does not check
Rust's aliasing rules.

## Lean model theorems (`verification/lean-model/`, CI job `lean`)

| What is proved | About what | What it trusts | What it does not cover |
|---|---|---|---|
| `withdraw_conserves`, `deposit_conserves`, `accepted_events_apply`, `balance_stays_in_range`, `closed_is_final`, `zero_amount_is_rejected`: one step of the rules keeps each law | The model (`LedgerModel/Model.lean`), not the Rust code | The Lean kernel, with only `propext`, `Classical.choice` and `Quot.sound` (`check-axioms.sh`); that `Model.lean` says what `specs/ledger.md` says (human review, plus `decide_matches_the_spec`, the scenario test, the witnesses and the spec mutants below); balances as unbounded `Nat` capped by `maxAmount = 2^64 - 1`, not `u64` arithmetic | Anything about Rust; sequences longer than one step |
| `decide_matches_the_spec`: `decide` on a status returns exactly what `contractTable` returns, for every status and every command, so every acceptance and every rejection code, the zero-amount rule and the `2^64 - 1` cap included | The model's `decide` on `Status`, not the Rust code | As above; `contractTable` in `Proofs.lean`, written by hand from the table in `specs/ledger.md` and not from `decide`, with the cap as the literal `2^64 - 1` (if it is wrong, the model is proved equal to a wrong rule); which code wins when several apply (the account's state first, then the amount), which the table does not order | `Account.decide` (the applied-ids check, see `applied_command_is_no_op`); `evolve`; anything about Rust |
| `applied_command_is_no_op`: a command whose id is in the applied list decides nothing | The model's `Account` (applied ids as a `List Nat`) | As above; one account, one writer | Ids larger than `u64` (the model allows them); a bounded retry window; races between writers (the shell's simulation covers those) |
| `Witnesses.lean`: each theorem's hypotheses can all hold for a concrete input | The model | The Lean kernel | Whether the theorems are strong enough (the spec mutants check that) |
| `spec-mutants.sh`: 16 deliberately wrong models each break at least one theorem: wrong limits (withdraw one over the balance, refuse a withdrawal of the whole balance, refuse a deposit that reaches the cap, cap one too high), close with money left, deposit adds one more, closed accepts or applies deposits, zero deposit accepted, and each of the seven rejection codes swapped for another (withdraw 0 rejected with `insufficient-funds` included) | The theorems in `Proofs.lean` | The mutations being a fair sample of likely spec errors; each mutant compiling | Any mutation not in the script |

## Lean differential and scenario tests (`crates/domain/tests/it/lean_oracle.rs`, CI job `lean`)

These are evidence, not proof: they compare outputs on samples.

| What is checked | About what | What it trusts | What it does not cover |
|---|---|---|---|
| `rust_core_agrees_with_the_lean_model`: the Rust core and the model print the same outcome for 60,000 generated commands (2,000 sequences of 30) | Shipped code: `decide`, `evolve` and `describe` on `Account`, applied ids included, against the compiled oracle `Main.lean` | The Lean compiler, not the kernel; `Main.lean`'s parser and printer (not proved); one fixed generator seed with ids below 40 and amounts of 0, below 200, or within 2 of `u64::MAX` | Inputs the generator never makes (large ids, mid-range amounts, more than one account) |
| `lean_model_meets_every_scenario`: the model gives the expected outcome on every line of `contracts/ledger/*.scenario` | The model, through the compiled oracle | The scenarios (human-owned); the Lean compiler; the shared outcome spelling (`opened`, `error <code>`, …) | Behavior the scenarios don't list |

Neither covers the shell, PostgreSQL, HTTP, serialization or concurrency.

## Aeneas on shipped code (`verification/aeneas/`, CI job `aeneas (experimental)`)

| What is proved | About what | What it trusts | What it does not cover |
|---|---|---|---|
| `amount_checked_sub_spec`: `Amount::checked_sub` returns `none` exactly when it would go below zero, else the exact difference | Shipped code, as translated to Lean by Charon and Aeneas (`LedgerProofs/Domain.lean`) | The Charon and Aeneas translation (not itself verified); the pinned nightly rustc Charon uses; Aeneas's Lean models of `u64` and `Result`; Mathlib; the Lean kernel, standard axioms only; `extract.sh --check` ignoring `Source:` line comments | Everything else in the translation |
| `decide_withdraw_spec`: the withdrawal rule accepts exactly when the amount is non-zero and covered by the balance | Shipped code: `decide_withdraw`, as translated | As above | `decide_deposit`, `close`, `evolve_status` (translated but no theorem); `replay` (Aeneas cannot extract it); applied ids; the shell |

The job is not a required check: it runs when `crates/domain/` or `verification/aeneas/` changes,
and weekly.

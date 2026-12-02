# Deeper verification

**Status:** the template ships **running, CI-checked examples** of every technique below (see
[Running examples](#running-examples)). Copy their shape when a component's risk justifies it.
Concentrate deep proofs under small, stable, reused cores; never on fast-moving glue.

## Choose by risk

| Tier | Obligations | Tools | Human authority |
|---|---|---|---|
| Routine | Existing contracts kept; no panics or overflow | The template's gates + targeted Kani harnesses | Auto-merge inside approved envelopes |
| Sensitive pure logic | Functional correctness of parsing, arithmetic, serialization, state transitions | Kani contracts; Verus for maintained abstract specs; Flux or Creusot pilots | Review new or weakened specs and assumptions |
| Unsafe or security-critical cores | Memory and layout; refinement to a trusted spec | Kani + Verus or Aeneas → Lean; Miri; a second engine (ESBMC) for critical harnesses | Review boundaries, stubs, axioms, FFI |
| Concurrent, distributed, cross-language | Model-specific safety and liveness | Loom or Shuttle; TLA+ or P models; deterministic simulation (turmoil, madsim); integration tests | Escalate outside validated envelopes |

## Tools, briefly

- **Kani:** bounded model checking plus function and loop contracts. Production-proven (Rust
  standard library CI runs 16,000+ harnesses per change; Firecracker, s2n-quic). Does not model
  concurrency or Rust's aliasing rules. Always use `kani::cover!` and record unwind bounds.
- **Verus:** deductive proofs in Rust syntax. Strong systems results; proofs can be several times
  the code (31K proof lines for 6.1K code lines in its SOSP 2024 study). Use for stable cores.
- **Aeneas → Lean (also via `cargo hax into lean`):** translates safe, sequential Rust into Lean
  for kernel-checked proofs. Microsoft's SymCrypt ships Lean proofs for production ML-KEM and SHA-3
  this way (237K Lean lines for 16.7K Rust). A successful translation proves nothing by itself;
  require named theorems and reject `sorry`.
- **Flux:** refinement types for bounds and numeric relations, with far less annotation than full
  proof tools.
- **`core::contracts`:** still a nightly experiment; don't design around it yet.

## The Cedar pattern: a Lean model as the oracle

AWS's Cedar keeps a small Lean model with proofs of its key properties, a separate production Rust
implementation, and differential random testing between them, and releases only when all three are
in sync. The proofs found 4 bugs; the differential and property tests found 21. Start here before
attempting full refinement proofs: build a Lean model of one decision function, prove its key
properties, run it as an oracle against the Rust core (and any Python or TypeScript caller), and
keep every disagreement as a regression fixture.

## Proofs and agents

- Agents write most proof text now, within fixed specs. Let them edit code and proof steps; never
  let them weaken a postcondition, strengthen a precondition, add an axiom or trusted function, or
  disable a check.
- Proof repair is partial: the best Verus repair tool fixes 88% on an easy benchmark but 29–41% on
  harder ones. Run repair as a budgeted loop; a proof that can't be repaired defers the PR.
- Route by obligation type: structural and arithmetic lemmas to agents; loop invariants, domain
  algebra and external-interface axioms to people.
- Run a prover bake-off on your own obligations before choosing (DeepSeek-Prover, Kimina, Goedel,
  Harmonic Aristotle, AlphaProof Code if available).

## Other checks worth adding when they apply

- **Miri** for any `unsafe` (strict provenance, several seeds).
- **cargo-fuzz** for every parser or decoder of untrusted input; keep the corpus and replay crashes.
- **Deterministic simulation** for networked or storage code: one seed reproduces one execution;
  add a determinism check that the same seed gives identical traces.
- **cargo-semver-checks** for published crates (it catches the breakages it has detectors for).
- **Runtime monitors** that check production behavior against the spec's invariants.

## Running examples

Each of these runs in CI on the example ledger. Copy the pattern for your own domain.

| Technique | Where | CI job | What it establishes |
|---|---|---|---|
| Kani laws | `crates/domain/src/proofs.rs` (`withdraw_conserves_value`, `deposit_conserves_value`, `accepted_events_always_replay`) | `kani` | The laws hold for every input |
| Kani function contracts | `#[kani::ensures]` on `Amount::checked_add`/`checked_sub`; `proof_for_contract` proves them; `stub_verified` reuses them | `kani` | Compositional proof: callers rely on the proved contract, not the body |
| Kani equivalence to a reference | `decide_matches_the_spec`: the rules equal `expected`, written straight from the spec table | `kani` | For every status and command, the code does what the table says |
| Lean reference model | `verification/lean-model/` (model, 6 theorems, compiled oracle) | `lean` | The spec's laws, kernel-checked, with only standard axioms |
| Differential test against Lean | `crates/domain/tests/it/lean_oracle.rs` (60,000 generated commands) | `lean` | The Rust core agrees with the proved model on every sample (Cedar pattern; evidence, not proof) |
| Aeneas → Lean on shipped code | `verification/aeneas/` (`extract.sh`, generated `Domain.lean`, `Proofs.lean`) | `aeneas (experimental)` | Kernel-checked theorems about the translated Rust itself (`checked_sub` exact; withdrawal accepts exactly when non-zero and covered) |
| Deterministic simulation | `crates/app/tests/it/simulation.rs` | `gate` | Under any interleaving of two clients: the history replays, no reported command is lost, none is applied twice |
| Fuzzing | `fuzz/fuzz_targets/parse_command.rs` | `fuzz` | The input parser never panics and round-trips (about 13 million inputs in 30 s locally) |
| Mutation testing | `cargo mutants --in-diff` | `mutants` (PRs) | The tests notice deliberate breakage in changed lines |

Local commands:

```bash
cargo kani -p domain -Z function-contracts -Z stubbing
cd verification/lean-model && lake build && ../check-axioms.sh AxiomCheck.lean && cd ../..
cargo nextest run -p domain --run-ignored only lean_oracle
cd fuzz && cargo +nightly fuzz run parse_command -- -max_total_time=60
AENEAS_DIR=/path/to/aeneas-release verification/aeneas/extract.sh --check   # after core changes
```

## What building these taught us

Setting the examples up for real surfaced problems that documentation alone would not have:

1. **The simulation found a real spec bug.** Version 1 of the ledger treated any command id lower
   than the last accepted one as already processed. With two concurrent clients, a lower id landing
   after a higher one was reported as applied and silently lost. Every unit test, property and Kani
   proof had passed, because all of them modeled a single writer. The fix changed the spec
   (version 2: exact idempotency keys). **Model concurrency explicitly; single-writer evidence says
   nothing about races.**
2. **Collections in the proved state make Kani time out.** With the applied-ids set inside the
   state, four of six proofs timed out at 120 s (they had taken about a second). Splitting the
   account into a small copyable `Status` (the rules) and an `Applied` set (bookkeeping) brought all
   six proofs to 3.5 s total. **Keep the proof target free of collections; prove the rules, test
   the bookkeeping.**
3. **Bounds are real.** The reference-equivalence proof first failed an unwinding check: comparing
   error codes as strings loops once per byte, beyond the bound of 3. Kani refused to call it
   proved rather than checking part of it. State and justify every unwind bound.
4. **Proofs catch what sampling misses.** A deliberate bug (rejecting a withdrawal of exactly the
   balance) was caught by Kani, the contract scenario and the Lean differential test, but by none of
   the four property tests: random amounts almost never equal the balance.
5. **Aeneas constrains names in shipped code.** Generated Lean breaks when a local variable or a
   struct field has the same name as a module of the crate. The money module is therefore `money`,
   not `amount`, and the rules use `request` and `fact` for their command and event. Aeneas also
   cannot extract `replay` (`try_fold` over a generic iterator), so only the rules are extracted.
6. **Generated proofs carry line numbers.** The Aeneas output embeds source line numbers, so a naive
   drift check fails on harmless edits; `extract.sh --check` ignores those comments.
7. **Several features are still unstable.** Kani's function contracts and stubbing need `-Z` flags;
   `stub_verified` needs the return type to implement `kani::Arbitrary`; Kani always prints internal
   warnings, so CI can't simply fail on warnings. `core::contracts` is nightly-only.
8. **Verus works only cleanly on a copy.** Verifying the shipped core would put a weekly pre-release
   (`vstd`) into its dependencies and need a newer compiler. A copy drifts: the copy made earlier in
   the same session already described the old, buggy retry rule. The template therefore uses Kani
   for Rust-level proofs and Aeneas → Lean for kernel-checked ones, and documents Verus.
9. **Fuzz targets live outside the workspace** (they need nightly), so cargo-deny, machete and the
   lint wall don't see their dependencies; keep that crate tiny.
10. **The fuzzer can't find spec gaps.** The parser accepts `1 open 5` and ignores the extra word;
    nothing crashes, so fuzzing is silent. Whether that is allowed is a spec question.
11. **Test harnesses have bugs too.** The first Lean differential test deadlocked: it wrote all input
    before reading output, and both pipe buffers filled. Write input from a separate thread.
12. **Cost.** Kani: 3.5 s for six proofs. Lean model: seconds after a one-time toolchain download.
    Aeneas: about a second to extract, about 15 s to check, after a one-time Mathlib download of
    several GB, which is why it runs as an experimental job only when the core changes.
13. **The guardrails themselves were untested.** Mutation testing on the first code-quality change
    showed `spec-evidence` and `layers` could be replaced by functions that always pass and every
    test stayed green: a weakened guardrail would be caught only by human review of `xtask/`. Both
    now have tests (including a run against this repository and a scratch one that must fail), and
    the new clippy lints found six spots of deep nesting and flag arguments in the same code.
    **Test the checks, not only the code they check.**

# Deeper verification

**Status:** the template ships **running, CI-checked examples** of every technique below (see
[Running examples](#running-examples)). Copy their shape when a component's risk justifies it.
Concentrate deep proofs under small, stable, reused cores; never on fast-moving glue. In a
generated project the Lean model and Aeneas are **opt-in** (Copier's `formal_model`, default
false) and Kani is always on ([The formal model is opt-in](#the-formal-model-is-opt-in)).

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

Differential testing only covers what its generators produce. Cedar's generators emit only valid
syntax trees, so it missed parser bugs, and a non-termination bug whose inputs were rare. Cedar
runs its large differential campaigns daily, about 6 hours per target, off the per-PR path; a
minimized corpus runs in regular CI (FSE 2024, arXiv 2407.01688; self-reported). The `lean` job
(here, and in a project with the formal model) is the per-PR part only: 60,000 generated commands
from one generator.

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

## Proving the right thing

A proof says "no input breaks this statement, under this model of the world". It never says "no
bugs": a proof of the wrong statement, or of a model that differs from the code, passes just as
green. Humans own what is proved (specs, the reference rules, the model, the examples); machines
check the proof text; every proof says what it trusts ([TRUSTED-BASE.md](../verification/TRUSTED-BASE.md)).
Sources: Fabio Akita's review of Anthropic's formal-verification post (secondary, opinion) and the
post itself (official, self-reported figures); see [sources.md](sources.md#proofs-and-specifications).

### Should this be proved?

Prove a component only if every answer is yes:

- [ ] **Objective spec:** the rule is a table, an RFC or a law, not a judgment call.
- [ ] **Slow to change:** the rule is unlikely to change in the next few months.
- [ ] **High cost of error:** a violation loses money, data or trust, not a cosmetic glitch.
- [ ] **Small isolated core:** the logic is pure and small enough to state in a page.

If any answer is no, use tests, observability and fast rollback instead. Proof is a
scoping tool, not a coverage tool: pick the small core, prove it, test the rest.

### The formal model is opt-in

A project made with Copier gets the Lean model only when it answers `formal_model` true (default
false; [ADR 0002](adr/0002-formal-model-opt-in.md)). The Lean model, its theorems, witnesses and
spec mutants, the Lean oracle with its differential and scenario tests, the `lean` CI job and
Aeneas all come with that answer and with nothing else. In our own runs Kani caught the one real
code bug a proof found (refusing a withdrawal of the whole balance, which the property tests
missed); the Lean model caught no code bug, and its value was showing the theorems were weaker than
the spec (10 of 16 spec mutants survived before the spec-table theorem); the one real spec bug came
from the simulation; and every new domain paid to rewrite the model, its theorems and its mutants.
Cedar saw the same ratio (proofs 4 bugs, differential and property tests 21; study, self-reported).

On in every project, whatever the answer: Kani on the core, including `decide_matches_the_spec`
(the code against the spec table), mutation testing, the simulation,
[TRUSTED-BASE.md](../verification/TRUSTED-BASE.md) for what the project has, human ownership of
the reference rules, and the reward-hacking rules below.

**Turning it on later**, when a rule passes every check in
[Should this be proved?](#should-this-be-proved): re-run Copier with the answer changed, review the
diff like any other, and model your own rules before the `lean` job can pass.

```bash
uvx --from 'copier==9.19.1' copier update --defaults --data formal_model=true --conflict rej
```

Or copy `verification/lean-model/`, `verification/spec-mutants.sh`, `verification/check-axioms.sh`,
`crates/domain/tests/it/lean_oracle.rs` (and its `mod` line) and the `lean` job from
[the template](https://github.com/pingu1m/rust-template) by hand; Aeneas is
`verification/aeneas/` and `.github/workflows/aeneas.yml`. Either way it is a gate change, made by
the owner in its own PR, with the `lean` check added to the required checks
([repository-setup.md](repository-setup.md#checklist-for-a-new-project)).

### Design for verifiability

- **Guard and proposer.** Let an unproven stage propose a value and a small proven guard clip it,
  so the law holds even when the proposal is garbage. Prove the guard, not the proposer.
- **Keep the proof target small.** The ledger proves `decide_status` and `evolve_status` on a
  copyable `Status` and tests the applied-ids bookkeeping (rule 2 below).
- **Budget for size.** The article reports about 23 lines of proof per line of code for seL4
  (200,000 for 8,700 lines of C) and about 33 for Anthropic's proofs (600,000 lines of Rocq per
  18,000-instruction binary). Those are the article's figures, not re-checked.

### Proof maintenance

- A proof that breaks on most business-rule changes is in the wrong place: move that rule to
  tests and record the move in an ADR.
- Proof repair is a budgeted loop (see [Proofs and agents](#proofs-and-agents)); a proof that
  can't be repaired defers the PR.

### Reward hacking

An agent told to change code until a proof closes can rewrite the code into something that
satisfies the proof trivially. So:

- Never change shipped code, a reference rule (`expected` in `proofs.rs`, and `Model.lean` when the
  project has the formal model) or an assumption only to make a proof close.
- A PR that changes core code and proofs together says which inputs now behave differently (the
  PR template asks). The contract scenarios and the golden event corpus must pass unchanged.
- The checks on the checks: `kani::cover!` in every harness, mutation testing on the code and on
  `xtask/`, and, with the formal model, witnesses for every Lean theorem with hypotheses
  (`LedgerModel/Witnesses.lean`), spec mutants that every theorem set must kill
  (`verification/spec-mutants.sh`), and the Lean model run against the approved scenarios.

### What proofs cannot stop

Leaked or misused credentials, an upstream fix that sits unreleased for months, and a patch to the
wrong entry point are not proof-shaped. Key custody and agent access are in
[security.md](security.md); how fast fixes reach this repository is in
[upgrade-cadence.md](upgrade-cadence.md).

## Other checks worth adding when they apply

- **Miri** for any `unsafe` (strict provenance, several seeds).
- **cargo-fuzz** for every parser or decoder of untrusted input; keep the corpus and replay crashes.
- **Deterministic simulation** for networked or storage code: one seed reproduces one execution;
  add a determinism check that the same seed gives identical traces.
- **cargo-semver-checks** for published crates (it catches the breakages it has detectors for).
- **Runtime monitors** that check production behavior against the spec's invariants.

## Running examples

Each of these runs in CI on the example domain. Proofs and mutation testing run after the merge,
not on the pull request ([landing.md](landing.md#the-slow-lane)). Copy the pattern for your own domain. Every
project has these:

| Technique | Where | CI job | What it establishes |
|---|---|---|---|
| Kani laws | `crates/domain/src/proofs.rs` (`withdraw_conserves_value`, `deposit_conserves_value`, `accepted_events_always_replay`) | `kani` | The laws hold for every input |
| Kani function contracts | `#[kani::ensures]` on `Amount::checked_add`/`checked_sub`; `proof_for_contract` proves them; `stub_verified` reuses them | `kani` | Compositional proof: callers rely on the proved contract, not the body |
| Kani equivalence to a reference | `decide_matches_the_spec`: the rules equal `expected`, written straight from the spec table | `kani` | For every status and command, the code does what the table says |
| Deterministic simulation | `crates/app/tests/it/simulation.rs` | `gate` | Under any interleaving of two clients: the history replays, no reported command is lost, none is applied twice |
| Fuzzing | `fuzz/fuzz_targets/parse_command.rs` | `fuzz` | The input parser never panics and round-trips (about 13 million inputs in 30 s locally) |
| Mutation testing | `cargo mutants` | `mutants` (`verify-main.yml`, after the merge) | The tests notice deliberate breakage in changed lines |

The formal model, in this repository and in projects generated with `formal_model` true:

| Technique | Where | CI job | What it establishes |
|---|---|---|---|
| Lean reference model | `verification/lean-model/` (model, 8 theorems, compiled oracle; the Python template carries the same directory) | `lean` | The spec's laws, kernel-checked, with only standard axioms: `withdraw_conserves`, `deposit_conserves`, `accepted_events_apply`, `balance_stays_in_range`, `closed_is_final`, `applied_command_is_no_op`, `zero_amount_is_rejected`, and `decide_matches_the_spec` (the model's `decide` equals the contract table, written separately as `contractTable`, for every status and command, every rejection code included) |
| Lean witnesses | `verification/lean-model/LedgerModel/Witnesses.lean` | `lean` | Every theorem's hypotheses can hold, so no theorem is vacuous |
| Spec mutation | `verification/spec-mutants.sh` (16 deliberately wrong models: wrong limits, wrong effects, changes after close, and each of the seven rejection codes swapped) | `lean` | Each wrong model breaks at least one theorem, so the theorems are strong enough to notice it |
| Lean model against the scenarios | `lean_model_meets_every_scenario` in `crates/domain/tests/it/lean_oracle.rs` | `lean` | The model gives the approved outcome on every line of `contracts/ledger/*.scenario` |
| Differential test against Lean | `crates/domain/tests/it/lean_oracle.rs` (60,000 generated commands) | `lean` | The Rust core agrees with the proved model on every sample (Cedar pattern; evidence, not proof) |
| Aeneas → Lean on shipped code | `verification/aeneas/` (`extract.sh`, generated `Domain.lean`, `Proofs.lean`) | `aeneas (experimental)` | Kernel-checked theorems about the translated Rust itself (`checked_sub` exact; withdrawal accepts exactly when non-zero and covered) |

Local commands:

```bash
cargo xtask kani                      # the `kani` job: CI's flags, a budget, covers checked
cargo xtask kani --harness <name>     # one harness, to time it
cargo xtask kani --slow               # the parked harnesses too, with a 30-minute limit each
cd fuzz && cargo +nightly fuzz run parse_command -- -max_total_time=60
```

With the formal model:

```bash
cd verification/lean-model && lake build && ../check-axioms.sh AxiomCheck.lean && cd ../..
verification/spec-mutants.sh
cargo nextest run -p domain --run-ignored only lean_oracle
AENEAS_DIR=/path/to/aeneas-release verification/aeneas/extract.sh --check   # after core changes
```

## Slow Kani harnesses

**Kani is for small pure rules that prove in seconds:** a status transition, a guard, checked
arithmetic, one command's decision over a copyable state. It is not for folds over event lists of
unknown length, or for states holding `String`s or collections: the solver unrolls every loop
and every byte compare. In the Vela adoption (December 2026, a 486,000-line workspace) about 20
harnesses of that shape never finished in 6 minutes, one finished proof used 57 GB and froze a
machine, and a worker day spent on proofs found no production bug; unit, property and
frozen-oracle differential tests carried those rules. So the `kani` job gives each harness two
minutes (about half a minute on a laptop), and a harness that needs more is narrowed with the
tactics below or parked.

Run the proofs with `cargo xtask kani` (`xtask/src/kani.rs`), never with a timer around
`cargo kani`: a `timeout` or `perl alarm` kills `cargo` and leaves `cbmc` running. The runner
starts Kani in its own process group, kills the whole group when its budget runs out, and fails
when a `kani::cover!` was not satisfied. Kani itself reports such a cover and still prints
`VERIFICATION:- SUCCESSFUL` with exit code 0, so without this check a harness whose assumptions
rule out its own case passes. Run one heavy build per machine: a proof next to another build is
slower and can starve it.

Narrow a slow harness first. The example's harnesses only add and subtract. Real business
arithmetic is where Kani stops scaling: in one project's drive (December 2026) a token bucket's
harnesses (millitokens times rate times elapsed milliseconds, all `u64`) took 1.5 to 2.5 minutes
each on a laptop, and one with a symbolic request time didn't finish in 15. The solver turns each
multiplication or division of two symbolic 64-bit values into a large circuit, so narrow those:

- **Stub what the obligation doesn't depend on.** `#[kani::stub(original, replacement)]` (the job
  already passes `-Z stubbing`) runs a replacement that returns `kani::any()` within the same bounds.
  Stubbing the retry-after division took that project's capacity harness from over 10 minutes to
  seconds. `#[kani::stub_verified(f)]` reuses a proved contract instead of the body, as the example
  does for `Amount::checked_add`.
- **A function with a contract can only be `stub_verified`, never plainly stubbed:**
  `#[kani::stub(f, ...)]` on a function carrying `kani::ensures` fails to compile (`Failed to find
  contract closure`). When some harnesses need a plain stub and others the contract, put the
  contract on an inner function (`pub(crate) fn rounded_charge` with the `ensures`, the target of
  `proof_for_contract` and `stub_verified`) and make the public function a contract-free wrapper
  around it, which harnesses may stub.
- **`stub_verified` costs what its contract states.** The solver assumes the `ensures` clause in
  place of the body, so a contract that restates the expensive arithmetic (`u128::from(usage) *
  u128::from(rate)`) is about as slow as the body: one drive's harness took 47 to 55 s with the stub.
  Prefer a contract that needs only comparisons (`result <= limit`, `result >= previous`).
- **Assume only what the domain guarantees, with `kani::assume`**, and say why next to it: a valid
  plan, a rate under its maximum. An arbitrary invalid value can overflow and make the law false as
  well as slow (Kani found exactly that in 6 s). A `kani::cover!` shows the assumed inputs exist.
- **Fix one symbolic value.** A request at the bucket's own time drops the `elapsed * rate` product
  (62 s instead of no answer). Move what that leaves out ("refill after a wait") to a property test
  and, with the formal model, a Lean theorem, and say so in the spec's Evidence cell.
- **Use a smaller width where the domain allows it**, such as `u32` for a count: the circuit for a
  product grows with the square of the width.
- **Split a harness by case** (one per command or status), so each case gets its own limit.
- **Try another solver for one harness:** `#[kani::solver(cadical)]` or `kissat`; per-harness
  solver choice is the tuning that cut one project's run from hours to minutes
  ([ci-budget.md](ci-budget.md)). Time both ways: in one drive kissat halved a rounding law
  (110 s instead of 210 to 238 s) and made another harness 12 times slower.

**Park what narrowing can't fix.** A harness that still needs more than the job's limit stays in
the code but out of the job:

```rust
// Too slow for the `kani` job's two minutes: about 4 minutes on a laptop, 128-bit product.
#[cfg_attr(kani_slow, kani::proof)]
#[cfg_attr(kani_slow, kani::unwind(3))]
fn rounding_never_overcharges() { /* ... */ }
```

A parked harness still compiles with every Kani run, so it can't rot, and `cargo xtask kani
--slow` proves it on request. It is not evidence: `cargo xtask spec-evidence` rejects a spec row
that cites only a parked harness, so the rule it covers needs a property, simulation or
differential test in its Evidence cell. Don't spend more agent time on a parked harness; move it
back when a refactor makes it fast, or delete it.

## Writing a harness

Each of these came from harnesses agents wrote in the Vela adoption:

- **Compile it.** `cargo xtask kani --harness <name>` before you call it done; a harness Kani never
  built proves nothing, and the gate's `cargo clippy` doesn't build `#[cfg(kani)]` code.
- **A symbolic input.** A harness over fixed values is a unit test that costs a solver run; write
  it as a test. `cargo xtask skill-eval` fails a harness with no `kani::any` (or `any_…` helper).
- **A cover for each path the assertion talks about**, and the runner fails when one is not
  satisfied. Check the cover against your own `kani::assume`s: an assumption that excludes the
  covered case makes the proof vacuous.
- **An unwind bound above every loop, including hidden ones.** Comparing strings or slices loops
  once per byte, so a harness that compares error codes needs `#[kani::unwind(N)]` with `N` above
  the longest one, and a comment saying why (rule 3 below).
- **Nondeterminism that means something.** A symbolic flag that matters only when another flag is
  true checks nothing when that flag is false; derive both from one symbolic enum, or assume the
  combination you mean.
- **No assertion messages formatted at run time** (`assert!(x, "{y}")`): formatting is code the
  solver must explore. Use a fixed message.

Time one harness before CI with `cargo xtask kani --harness <name>`; Kani's log
(`target/kani/kani.log`) ends each harness with `Verification Time`. CI's runner can be several
times slower than a laptop, so a harness that takes more than about 30 seconds locally is worth
narrowing first.

## Rules learned from running the examples

Each rule below came out of running these examples, not from documentation:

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
3. **Bounds are real.** Comparing error codes as strings loops once per byte, beyond an unwind
   bound of 3, and Kani then fails the unwinding check rather than proving part of the harness.
   `decide_matches_the_spec` sets the bound to 20, above the longest code, and says why next to
   it. State and justify every unwind bound.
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
8. **Verus works cleanly only on a copy.** Verifying the shipped core would put a weekly
   pre-release (`vstd`) into its dependencies and need a newer compiler, and a copy drifts from the
   code it mirrors as soon as a rule changes. The template uses Kani for Rust-level proofs and
   Aeneas → Lean for kernel-checked ones, and documents Verus.
9. **Fuzz targets live outside the workspace** (they need nightly), so cargo-deny, machete and the
   lint wall don't see their dependencies; keep that crate tiny.
10. **The fuzzer can't find spec gaps.** The parser accepts `1 open 5` and ignores the extra word;
    nothing crashes, so fuzzing is silent. Whether that is allowed is a spec question.
11. **Test harnesses have bugs too.** A differential test that writes all input before reading
    output deadlocks once both pipe buffers fill; `lean_oracle.rs` writes input from a separate
    thread.
12. **Cost.** Kani: 3.5 s for six proofs. Lean model: seconds after a one-time toolchain download.
    Aeneas: about a second to extract, about 15 s to check, after a one-time Mathlib download of
    several GB, which is why it runs as an experimental job only when the core changes.
13. **Test the checks, not only the code they check.** An untested guardrail can be replaced by a
    function that always passes and every test stays green; mutation testing on `xtask/` shows
    this. `layers` and `spec-evidence` have tests that run them against this repository and
    against a scratch repository that must fail, `tidy` has tests for each rule, and the agent
    permissions in `.claude/settings.json` are tested against the no-go list in `AGENTS.md`.

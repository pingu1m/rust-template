# Test quality

**Status:** every check in the table below is in the template. The open questions at the end are
not answered yet.

How this template tells a strong test from a weak one when agents write most of the tests, and the
research behind each choice. Sources are in [sources.md](sources.md#test-quality-see-test-qualitymd).
The general testing rules (expected values from the spec, behavior through the public interface,
characterization tests before a refactor) are in [code-quality.md](code-quality.md#tests).

## The rules in short

| Weakness | What catches it here | Strength |
|---|---|---|
| An assertion that can't fail (`assert!(true)`, `assert_eq!(x, x)`) | clippy `assertions_on_constants` and `eq_op`, in the gate | Blocks the merge |
| A mock in a test of the pure core | `domain` is pure, so there is nothing to mock, and the workspace has no mock crate (adding one is a dependency change the owner approves) | Blocks the merge |
| A test that runs the code but would not notice it breaking | One deliberate break per new rule before landing; cargo-mutants after the merge | Before landing by hand, then fixed forward |
| An expected value copied from what the code does today | Expected values come from the spec and the contract scenarios; Kani checks `decide` against a transcription of the spec table; mutation testing | Review, then mutation |
| A Kani proof that passes because its assumptions rule out every input | `kani::cover!` on both the accepted and the rejected path of every harness; `cargo xtask skill-eval` fails a `#[kani::proof]` harness without one | Blocks the merge |
| A property whose inputs never reach the edge | Generated command sequences mix every command kind, with amounts from 0 (the `zero-amount` edge) to 999 against balances built from the same range, so overdrafts and exact-balance withdrawals occur | Review |
| A simulation too weak to see a race | `the_simulation_catches_a_store_that_loses_updates` | Blocks the merge |
| A spec invariant nothing checks | `cargo xtask spec-evidence`: every invariant names a test, harness or contract that exists | Blocks the merge |
| Coverage as a target | Not used as a gate | — |

## Mutation testing: cargo-mutants, after landing

- **Not part of landing** ([landing.md](landing.md#the-slow-lane)). Before landing, break each new
  rule once on purpose and see a test fail. A pull request's `mutants` job only lists the mutants
  of the changed lines.
- **It runs after the merge** over the whole workspace (`verify-main.yml`), and in `just test-slow`
  over what changed since the last passing run, with nextest and a 120-second timeout per mutant.
  The Postgres crates need `-- --run-ignored all` and a database, or every store-pg mutant is
  reported missed: `just test-slow` starts a throwaway Postgres in Docker when `DATABASE_URL` names
  none.
- **Missed and timed-out mutants fail the run;** a timeout is not a kill. Unviable mutants (ones
  that don't compile) are reported but don't fail it. Fix forward with the test that was missing.
- **Exclusions carry a reason.** `.cargo/mutants.toml` excludes the Kani harnesses (Kani checks
  them, the test suite can't). Each exclusion has its reason as a comment, and the file is
  owner-reviewed. The gate tooling itself has no exclusions: its tests run the gates in an empty
  scratch folder, where every gate fails in milliseconds.
- **Equivalent mutants are handled by hand.** cargo-mutants does not detect them. Rewrite the code
  so the mutant is no longer equivalent, or exclude it in `.cargo/mutants.toml` with the reason.

## Coverage is not a gate

The largest study of the question (Inozemtseva and Holmes, ICSE 2014: 31,000 suites over five Java
systems) found only a low to moderate correlation between coverage and fault detection once the
number of tests is controlled for. Coverage shows what is untested; it says nothing about whether
the tests that run would notice a fault, which is exactly how an agent's weak tests reach 100%. That
is why this template gates on mutation of the changed code and not on a coverage number.

## Proofs and properties

- **Kani proves; proptest samples.** The per-command laws are proved for every input
  (`crates/domain/src/proofs.rs`); sequence laws (replay, retry, conservation, close is final) are
  sampled by proptest over generated histories. The spec says which is which.
- **A proof needs a cover.** A Kani harness whose `kani::assume` rules out every input passes
  without checking anything. `kani::cover!` makes Kani report whether each named path is reachable,
  so an unreachable path shows up as a failed cover.
- **Failures replay.** proptest saves the seed of every failure under `proptest-regressions/` and
  reruns it first; commit those files.
- **No retries.** The nextest `ci` profile never retries a failed test: a flaky test is a bug to
  fix (`.config/nextest.toml`).

## Tests under load

The gate runs next to other work: other agents' builds, another lane's gate. In the Vela adoption
(December 2026) two tests that take 7 s alone timed out at 120 s at load 13, and both had real
causes, not bad luck:

- **A frozen test clock against code that polls on real time.** The test fixed the clock while the
  client waited for a deadline measured on it, so the client waited for the wall-clock timeout.
  Advance the test clock in the test (or inject the waiting too); never mix a frozen clock with
  real-time polling.
- **A self-test that raced its own background build.** A test that starts work in the background
  waits for that work's completion signal, not for a sleep.

A test that fails only under load is a bug in the test or the code, never a flake to retry (the
nextest `ci` profile has no retries). Run one heavy build per machine; `cargo xtask ci` and `fast`
name every missing gate tool before the first build, so a missing tool costs seconds.

## Ports, time and test doubles

- A test never picks a port and hopes it stays free: it binds port 0 and reads back the port it got.
- A test waits for an event (a line, a signal, a response, a state), not for a time.
- Many small database writes in a test's setup go into one transaction.
- A double that stands in for another program's answers comes from that program's real output:
  generate the fixtures with a command kept in the repository and check that they are current;
  never write them by hand.

## Fixture data

Fixtures, corpora and scenarios use synthetic names and values: in the adoption a guard caught a
real person's name in a fixture. A file that holds hidden characters on purpose (a parser's test
data) is exempt from tidy's invisible-character rule by its exact path only
(`TEST_DATA` in `xtask/src/hidden_chars.rs`, never agent config or docs).

## What studies say about LLM-written tests

- **Oracles follow the code, not the intent.** Asked for an assertion, GPT-3.5 tracked what the code
  actually did; on buggy code its accuracy fell by 8–9 points (24 Java projects, arXiv 2410.21136).
  A test generated from buggy code locks the bug in. Write expected values from the spec first.
- **Agents mock more.** Across 2,168 TypeScript, JavaScript and Python repositories in 2025, 36% of
  agent commits that changed tests added mocks, against 26% for other commits (Hora and Robbes, MSR
  2026; correlational, fault detection not measured).
- **Agent mocks run, but are not faithful.** On MockBench (165 tasks from Java and Python projects),
  coding agents produced far more executable mocks than plain LLMs but no better behavior fidelity
  or interaction-fault detection (preprint, October 2026).
- **Assertion counts are a weak signal.** In a study of LLM-written Java tests, 92.8–99% showed
  "assertion roulette" (several unexplained assertions), a style smell that says little about
  whether a test can fail (arXiv 2410.10628). So the template checks only what is cheap and certain
  and leaves strength to mutation testing.

None of these studies is on Rust; the lessons are about how models write oracles, not the language.

## Open questions

- Measured diff-scoped cargo-mutants run times and equivalent-mutant rates on a larger Rust
  codebase.
- What mutation-score threshold suits agent-written code (this template requires no missed mutants
  on changed lines, which works while the core is small).
- Whether late-2026 frontier models still write implementation-following oracles in Rust, and
  whether instructions in agent config reduce it.

# CI budget

**Status:** the template's CI runs the gate, Kani, the Lean model with its differential test, a
60-second fuzz run, diff-scoped mutation testing and, when the core changes or weekly, the
experimental Aeneas job. The budget
rules, caching and deferred-check machinery below apply as volume grows.

## Targets (design targets, not benchmarks)

- **6–10 minutes** of blocking time per admitted PR on a warm cache: about 2 minutes to build,
  2–3 to verify, the rest for planning and the merge queue.
- **Per proof obligation:** 30 seconds normally, 120 seconds hard limit in the fast lane. Over the
  limit the result is `inconclusive`: split it, repair it, or queue it for deep verification. Never
  a pass.
- Cold rebuilds and large proofs get their own lane. Oversized changes queue, split, or fail closed.

## Illustrative daily budget at 3,000 PRs

| Work | Allocation | vCPU-hours/day |
|---|---|---:|
| Build, affected tests, fixed-seed properties | 3,000 × 18 vCPU-min | 900 |
| Extra proof obligations | 450 PRs × 8 vCPU-min | 60 |
| Diff mutation testing | 600 PRs × 12 vCPU-min | 120 |
| Merge-queue batches | 600 × 6 vCPU-min | 60 |
| Full-suite shadow audits | 60 × 60 vCPU-min | 60 |
| Fuzzing, simulation seeds, deep proofs (fixed pools) | 3 × 200 | 600 |
| **Total with a 20% reserve** | | **2,160** |

That is about 90 vCPUs on average. Plan with your own rates; this excludes people and the AI tokens
spent writing proofs.

## What saves time, from safest to riskiest

| Kind | Examples | Assurance lost |
|---|---|---|
| Exact reuse | Build once and share the nextest archive; `cargo verus verify` re-verifies only changed crates; trusted action caches | None, if cache keys are complete and the producer is trusted |
| Modular reasoning | Reuse caller proofs when an implementation changes behind an unchanged contract | None, if callers depend only on the contract |
| Probabilistic omission | Predictive test selection; bounded fuzzing and simulation | Some; never in place of a required proof |

Evidence for the numbers: tuning Kani's solver per harness cut one project's verification from
2 h 20 min to 15 min; Meta's predictive test selection halved test cost while keeping over 99.9% of
faulty changes caught; Anthropic reports agentic coding multiplied its CI jobs 25x in six months.

## Never count these as merge evidence

- `cargo verus focus` (skips dependency proofs) and other development shortcuts.
- Solver-answer caches such as `z3cache`: their author says to turn them off in CI, because anyone
  who can write the cache can forge a proof.
- Proof search inside CI: the agent submits the proof; CI only checks it.
- Predictive test selection in place of a required check.
- Timeouts or exhausted budgets.

## Rust build hygiene

- Compile once per candidate; shard tests from one nextest archive.
- Isolated, writable target directories restored from trusted snapshots; `sccache` or a remote
  action cache keyed by toolchain, target, features, profile, flags, build scripts and environment.
- Benchmark mold or wild and Cranelift for development builds; always check the production LLVM
  build.
- Profile every Kani harness (solver, time, memory, unwind bound) and pick the solver per harness.

## Batching and deferred checks

- Merge-queue batches of about 5. With a 2% per-change failure rate a batch fails about 10% of the
  time and finding one culprit takes about 3 bisection steps; shrink batches when failures rise.
- Checks that run after merge can't vouch for a change retroactively. Keep a "last fully verified"
  marker: nothing deploys until its deep checks pass; a failure freezes everything built on the
  change, bisects, and reverts or quarantines it.

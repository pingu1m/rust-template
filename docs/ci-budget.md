# CI budget

**Status:** the template's CI runs the gate, Kani, the Lean model with its differential test, a
60-second fuzz run, diff-scoped mutation testing, the PostgreSQL `store-integration` job and the
`package` image build and, when the core changes or weekly, the experimental Aeneas job. A project
generated with `formal_model` false (the default) has no `lean` or `aeneas` job; one generated
with true has both ([deeper-verification.md](deeper-verification.md#the-formal-model-is-opt-in)). Every
merge to `main` runs all of it again plus whole-workspace mutation testing (`verify-main.yml`). The
budget rules, caching and deferred-check machinery below apply as volume grows.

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
spent writing proofs ([agent-cost.md](agent-cost.md) covers tokens).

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

## Budget at high PR volume

Recommendations from the 2026-12 research on CI at volume; links are in [sources.md](sources.md).

### Time target

- Keep the **required gate at or under 10 minutes wall time**, and track **p95 as well as the
  median**. The 10 minutes is guidance, not an experiment: DORA's "upper limit of about 10
  minutes" (official), the XP ten-minute build (guideline) and Meta's design goal for diff-time
  results (study, self-reported).
- Google (Jaspan and Green, IEEE Software 2023) found **no magic threshold**: every cut helps, and
  **predictability matters on its own**, because developers decide to switch tasks from how long
  they expect a build to take (study, read through a vendor summary).
- Breaking a p95 target two days in a row is a bug: split, scope, cache or move the check before
  adding runners (opinion).

### The shape every large operator uses

Google, Meta, Uber, BMW, GitHub and Shopify all run three stages (study, self-reported):

| Stage | What it does | In this template |
|---|---|---|
| Fast pre-merge gate | Selected checks on the PR | `pull_request`: `gate`, `kani`, `lean` (formal model only), `fuzz`, `mutants`, all required by the ruleset |
| Merge queue | The same checks on main plus the PRs ahead | `merge_group`: the same jobs; `mutants` runs on `pull_request` only |
| Full post-merge run | Catches what selection missed; a failure triggers a revert | `verify-main.yml` on `push` to main reruns `ci` and mutates the whole workspace, then moves the `verified` branch (the "last fully verified" marker above, which gates deploy); Aeneas (advisory) runs weekly and when the core changes |

**Git hooks are fast feedback only; the required `gate` job is the gate.** Agents and tools skip
them (`--no-verify`, Aider's default, some editors' commit buttons), so every hook check also runs
in `cargo xtask ci`. `.pre-commit-config.yaml`, installed by `cargo xtask hooks`, runs a pre-commit
stage under 2 s (gitleaks on staged changes, merge markers, files over 512 KB, private keys,
`cargo fmt --check`, typos) and a pre-push stage under 30 s
on a warm cache (`cargo xtask fast`, the same command as the Stop hook). If pre-push grows past
30 s warm, move the slow part to CI; don't add skips.

`ci.yml` cancels a superseded run on a PR branch; `verify-main.yml` never cancels: every merge
gets its own post-merge run, so a failure points at one merge and bisection has a finished run on
each side.

### Levers, in order of size

- **Test selection** is the biggest lever once the suite is big (the Meta figures above). It is
  safe only with the full post-merge run: at a fixed budget of 2,000 tests per commit, Google
  caught only 40% of failing commits before merge and relied on post-submit for the rest (study).
  This template runs every test on every PR today, so it needs no selection yet.
- **Caches** cut 10–30% of median wall time in independent reports (Mercari, Sentry), not the
  2–8x of vendor headlines (study, self-reported; Sentry's write-up is vendor-conflicted). A cache
  is only as correct as its keys: let **only CI write to the cache** and wipe a poisoned one
  (official, Bazel docs). For Rust, `sccache` can't cache bin or proc-macro crates or incremental
  builds (official), so measure before claiming a saving. Here only CI runs write the
  `Swatinem/rust-cache` entries.

### Flaky tests

The nextest `ci` profile keeps `retries = 0`: a retry in the gate hides flakes. When flakes
appear, adopt this policy (Uber, Slack: study, self-reported; build no tooling before then):

1. Detect automatically: a test that fails, then passes an identical rerun, or fails once in a
   sliding window of recent runs, is flaky.
2. Move it off the blocking path but **keep running and reporting it**.
3. File it automatically to the owner from `.github/CODEOWNERS`.
4. Bring it back automatically after N consecutive passes (N = 20 is our pick; no source publishes
   one).
5. **Never quarantine critical tests:** the property tests, contract scenarios, Kani harnesses and
   (with the formal model) the Lean differential test that `specs/` names as evidence.

### Merge queue and revert, as volume grows

- At 1,000 PRs a day (about 42 an hour) with a 10-minute gate, one build at a time clears about 6
  an hour, so concurrency or grouping is required (arithmetic).
- Raise GitHub's merge-queue **build concurrency** (1–100; start around 10–20) and **group size**
  (max PRs per merge, 1–100; start around 5–10) as the queue grows, and keep the status-check
  timeout a little above the gate's p95 (official settings; starting values are opinion). Shopify
  used batches of 8 with at most 3 in flight (study, self-reported, 2019). Shrink groups when their
  failure rate rises.
- Add an **evidence-gated auto-revert** after merge, like Google's SafeRevert (study, about 34,000
  real breaking changes): rerun to rule out a flake, find the culprit with a flake-aware search,
  and open a revert PR through the queue only when the culprit is clear; otherwise open an issue
  and hold deploys. Never revert on one red run. Recommendation only; nothing is built.

### Agents raise volume

Agentic coding multiplied Anthropic's CI jobs 25x in six months (vendor, above). Budget the
**queue**, not just the job: track queue wait p50 and p95 (enqueue to merge) and **builds per
merged PR** (Uber's cost metric: retries, re-queues and speculation all show up in it), next to
CPU hours.

### Job timeouts

Every job in `.github/workflows/` has `timeout-minutes`. The timeouts on the required path are
above 10 minutes; they are hard caps for a hung job, not the budget, and stay as they are. The
"public" column is the template's own `ci` runs (December 2026, warm cache, public repository:
4-vCPU runners); the required path takes about 2 minutes wall time there because the jobs run in
parallel. The "private" column is a project made from the template in a private repository on the
free plan, whose `ubuntu-latest` runners have 2 vCPUs (three PR and three `verify-main` runs,
December 2026, first one cold): budget with that column when your repository is private.

| Job | Required | `timeout-minutes` | Measured, public | Measured, private |
|---|---|---:|---|---|
| `gate` | yes | 20 | 0.4–0.9 min | 0.8–2.2 min |
| `kani` | yes | 30 (60 on main) | 0.5–0.8 min | 0.7–0.9 min with the example's harnesses; 27 min for one real domain's four harnesses before they were narrowed ([Kani](#kani)) |
| `kani-slow` (push to main only) | no; `verified` waits for it | 90 | about the `kani` job's time while no harness is in the `slow` module | not measured yet |
| `lean` (formal model only) | yes | 20 | 0.6–0.8 min | 1.2–1.6 min |
| `fuzz` | yes | 15 | 1.8–2.0 min | 2.3–2.6 min |
| `mutants` | yes (PRs only) | 30 | 0.4–0.7 min on small diffs; 9.9 min on the 9,000-line diff that added the service (241 mutants, Postgres tests included) | 0.8–1.7 min on small diffs; 5.5 min on a 2,500-line domain replacement (134 mutants) |
| `store-integration` | no (not yet) | 15 | 0.8–1.9 min (cold sqlx-cli install on the first run) | 0.8–3.6 min |
| `package` | no | 20 | 1.9–2.0 min | 3.0–3.7 min |
| `aeneas` (formal model only) | no | 45 | about 5 min | 12 min (one run, about 1 min of it freeing disk) |
| `verify-main` `mutants` (whole workspace, push to main) | no | 60 | 20–23 min on a project made from the template (20 min 26 s and 22 min 36 s of a 22 min 50 s run); it is the slowest job, so `verified` trails `main` by about 23 minutes | 25–31 min, so `verified` trails `main` by about half an hour |
| `generated-project` (Copier into a temp dir, then that project's `cargo xtask ci`; template only, once per `formal_model` answer) | no | 30 | not measured yet; a cold cache builds the whole workspace once per answer | not run (template only) |

`store-integration` and `package` run in parallel with the required jobs, so they add no wall time
to a PR (measured on the two runs of the PR that added them, December 2026). The whole-workspace
`mutants` run after merge is kept whole on purpose: it is what lets `verified` vouch for every
line, and the PR-time `mutants` job only sees the diff. The price is the lag above: a merge is
deployable about 23 minutes after it lands. Shard that run (`cargo mutants --shard k/n` across a
job matrix) when the lag starts to matter. `generated-project` runs on pushes to `main` and on PRs
that change what Copier reads or the gate checks (`copier.yml`, `*.jinja`, `docs/`, `plans/`,
`AGENTS.md`, `xtask/`, `specs/`, `verification/`).

### Kani

A harness's time grows with the arithmetic it reasons about, not with its length. The example's
harnesses only add and subtract and take about a second each; one project's token-bucket harnesses
(products of 64-bit values) took 1.5 to 2.5 minutes each on a laptop and 4 to 7 times that in CI on
a private 2-vCPU runner, and the same commit's harnesses ran up to 25% slower on one run than on
another (measured, December 2026). That project's `kani` job passed its pull request at 27 of 30
minutes and was cancelled at 30 on main, so `verified` stayed behind.

So the `kani` job runs the harnesses in parallel (`--jobs`, one per vCPU) and gives each its own
limit: 5 minutes on a pull request and in the merge queue, 10 minutes on a push to main, with the
job capped at 30 and 60 minutes. A pull request that passes leaves every harness, and the job,
twice its time on main. A harness over its limit fails the pull request with `CBMC timed out`, and
the summary names it. The budget (opinion): keep each harness under half its limit and the job
under 15 minutes in the pull request's log. Each harness's block in the log starts with
`Thread <n>: Checking harness <name>...` and ends with `Verification Time: <seconds>`. Narrow a
slow harness ([deeper-verification.md](deeper-verification.md#slow-kani-harnesses)) rather than
raising a limit; a limit is a gate setting, so raising one is the owner's call.

A law that stays over budget after narrowing, because the expensive arithmetic is the law itself,
moves to the proofs' `slow` module behind the domain's `kani-slow` feature. The `kani` job never
builds it; the `kani-slow` job, on every push to main, runs every harness with the feature on and
30 minutes per harness (job capped at 90), in parallel with the other post-merge jobs. It is part
of the `ci` workflow that `verify-main` calls, so `verified` moves only when it passes: every
harness runs on main before a deploy can see the commit. The cost is the delay: a pull request
that breaks a slow law merges, fails on main and holds `verified` back until a fix lands. With
nothing in `slow` the job reruns the fast harnesses, about a minute.

## Private repositories on the free plan

GitHub's free plan includes 2,000 Actions minutes a month for private repositories (public ones
are free and unmetered). This pipeline spends about 60 to 90 runner minutes per merged PR on a
private 2-vCPU runner: the PR's jobs and `verify-main` (its whole-workspace
`mutants` alone is 25 to 31 minutes). That is roughly **25 merges a month**. When the minutes run
out, every job is refused before it starts (`The job was not started because recent account
payments have failed or your spending limit needs to be increased`), so PRs get no evidence and
`verified` stops moving; deploys wait, by design, since nothing moves `verified` by hand. Choose
before it happens:

- make the repository public (minutes are free, and the rulesets work: [repository-setup.md](repository-setup.md));
- set an Actions spending limit above zero under the account's Billing settings (or buy a plan
  with more minutes);
- trim what runs per merge, such as running `verify-main`'s whole-workspace `mutants` on a
  schedule instead of on every push (`verified` then moves less often). Each trim is a gate
  change, so the owner makes it in its own PR.

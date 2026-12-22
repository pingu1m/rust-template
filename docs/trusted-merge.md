# Trusted merge: most PRs on evidence, few on people

**Status:** the evidence file, the evidence bundle of every required job, the gates, the PR
relation declaration and the lane-D paths (behind CODEOWNERS, tested by
`xtask/src/agent_settings.rs`) are in the template. The merge controller,
lanes, routing rules, audits and metrics below are to **build**, in shadow mode first. A project
generated with `delivery` prototype has no pull requests, CI or second reviewers: the author
reviews and ships (`docs/prototype-flow.md`).

## Private repositories on a free plan

Everything on this page that blocks a merge server-side (required checks, code-owner review, the
merge queue, a protected `verified`) needs rulesets, and GitHub refuses rulesets and branch
protection on a private repository on a free plan (`HTTP 403 Upgrade to GitHub Pro or make this
repository public`). There, a red PR merges like a green one, and nobody needs `--admin`: in a test
project a spec PR merged with a red `gate` and turned `main` red until the next PR. CI still runs
and reports, and `verify-main` still refuses to move `verified` past a red commit, which is the
one guard that holds. The options:

- **Make the repository public:** every rule here works, free.
- **A paid plan** (GitHub Pro, Team or Enterprise): every rule here works on a private repository.
- **Stay private and free, and treat CI results as advisory:** give the merge credential only to a
  bot or merge controller that merges a PR when every required job passed (the evidence bundle
  records them), take merge rights away from agents, agree that people don't merge red, and treat a
  red `verify-main` as an incident (revert first). This is a convention, not enforcement: anyone
  with write access can still merge.

## The goal and its honest limit

Aim for **evidence-qualified automation**, not "AI-approved code". Humans approve meaning; machines
check conformance; a PR without enough evidence is repaired, rejected or deferred automatically. It
is never pushed to a human just because it is unclear, and never merged just because the review
budget ran out.

No public system has shown near-total unattended merging across unrestricted code. The closest
evidence is selective: Meta's RADAR auto-approved 60% of *eligible* diffs; Lauren Tan's Grok Bot
team merged about 11,000 PRs a month at roughly 0.5% reverts; OpenAI made human review optional on
one internal codebase. How far you get depends on one number: **the share of PRs that keep existing
contracts** rather than change behavior. Measure it first.

## The core idea: proof-carrying changes

Each PR must establish: *given this trusted baseline, toolchain and approved contract, this exact
merge candidate satisfies the obligations that repository policy derives for this change, under
these listed assumptions.* The agent is an untrusted producer of code and evidence; a protected
controller decides what must be shown and checks it (the proof-carrying-code model).

Every PR declares its relation (the PR template asks):

| Relation | Obligation | Evidence |
|---|---|---|
| Equivalence (refactor) | Same observations for every valid input | Old-vs-new comparison: Kani symbolic, property-based differential, or a proof |
| Same contract | New code satisfies the unchanged spec | Properties, contracts, proofs all still pass |
| Bug fix | Unchanged outside the defect; corrected inside | Failing test first, then the above |
| New behavior | The spec changes; a human approves it | Semantic-change lane |

## Lanes

The lane is **computed by the controller** from the diff and policy, never declared by the agent.

| Lane | What qualifies | Required evidence | Human |
|---|---|---|---|
| A. Mechanical | Formatting, dependency patch bumps with exact lockfiles, known codemods from an allow-listed source | Gates on the merge candidate; equivalence where it applies | None |
| B. Contract-preserving | Specs and contracts unchanged; no new trust assumptions | All gates, properties, contracts, proofs for affected obligations | None |
| C. Bounded behavioral | Low-risk by calibrated score; reversible behind a flag | B plus differential checks, AI counterexample search, canary rollout | None, with staged release |
| D. Human | Spec or contract change; trust boundary (unsafe, FFI, new dependency, toolchain, gate config, policy); high-consequence areas; unknown scope; contradictory evidence | Evidence bundle plus the owner's decision | **Yes** |
| Audit overlay | A small random sample from A–C, with known probability | Full human review before merge | Yes |

**Hard exclusions** (always lane D, whatever a risk score says): auth, payments, privacy, migrations,
`unsafe`/FFI, concurrency primitives, persistence formats, public APIs, specs, contracts, gate and
CI config, dependencies, toolchain, agent config.

### Lane-D paths

Every path below is human-owned: `.github/CODEOWNERS` routes it to the owner, and a test in
`xtask/src/agent_settings.rs` fails if a path in this list loses that. An agent may edit these
paths in its branch when its task says the owner approved the change; the owner's review of the
PR is the guard, not a prompt in the session (`ask` rules stop unattended sessions,
[agent-setup.md](agent-setup.md#hooks-and-permissions)). The no-go paths in `AGENTS.md` are denied
outright. Attacks have
arrived through each of the agent-config paths ([security.md](security.md)).

- Intent: `specs/`, `contracts/`, `docs/adr/`
- Agent config: `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.agents/`, `.mcp.json`, `.codex/`, `.gemini/`, `.cursor/`, `.vscode/`
- Repository policy: `.github/workflows/`, `.github/CODEOWNERS`, `renovate.json`, `.pre-commit-config.yaml` (git hooks)
- Toolchain and package-manager policy: `rust-toolchain.toml`, `deny.toml`, `.cargo/config.toml`, `Cargo.toml`
- Gates: `xtask/`, `clippy.toml`, `verification/`, `fuzz/`, `crates/domain/src/proofs.rs` (Kani reference)
- Stored history: `migrations/`, `contracts/events/`, the upcaster `crates/domain/src/upcasting.rs`
- The API contract: `contracts/api/`
- Packaging and template sync: `Dockerfile`, `copier.yml`

Not a path, still lane D (to build in the controller): a lockfile diff that adds a crate name,
because models invent package names that attackers then register ([security.md](security.md)).

## The merge controller (to build)

Holds the only merge credential; agents never do. Sequence:

1. **Normalize:** reject malformed or overlapping work; identify the source and requirement.
2. **Hard exclusions:** route to lane D before any scoring.
3. **Build the merge candidate** (GitHub merge queue, `merge_group` event) and compute the affected
   obligations. Evidence from the PR branch alone authorizes nothing.
4. **Verify the evidence independently:** the producer (protected CI), the binding (exact tree), the
   validity (results, proof outcomes, assumptions unchanged), freshness.
5. **Cumulative check:** evaluate the cumulative diff against a fixed trusted anchor, so a series of
   innocent-looking PRs can't erode an invariant.
6. **Decide:** allow, human, repair, reject or defer. Never a bare confidence number.
7. **Audit overlay:** random selection with recorded probabilities.
8. **Merge, then release separately:** behavior changes ship behind flags and canaries.
9. **Close the loop:** freeze a lane on any severe escape; keep counterexamples; recalibrate without
   silently relaxing.

Write the policy as default-deny OPA/Rego over the verified evidence facts, tested with `opa test`,
and protect it like a spec. Copy Claude Ship's split: the reviewer *finds*, the repair agent
*fixes* (and cannot approve or merge), the approval policy *decides*, the merge queue *merges*.

## Risk features (computed outside the agent)

| Feature | Inputs | Effect |
|---|---|---|
| Blast radius | Reverse dependencies, public API, data touched | Wider reach needs stronger evidence |
| Change impact | Call-graph changes, affected obligations, uncovered code | Unknown impact blocks the fast lanes |
| Criticality | The hard-exclusion areas above | Lane D |
| Churn | Lines, files, overlapping PRs | Expanded checks |
| Novelty | New change type, missing features, calibration drift | Abstain to lane D or defer |

Risk scores allocate attention; they never authorize a merge. Offline, Meta's risk-aligned diff
risk model caught 42.3% of severe incidents when gating 10% of diffs, against 27.9% for a logistic
regression baseline (study, self-reported): even the best published model misses most incidents
at that budget.

## Routing rules v0 (to build; shadow mode: label only, do not enforce)

**Rules first, score second, audit always.** Vercel (58% of PRs merge with no human; 0 of 671
skipped PRs reverted) and Meta (RADAR) both route this way (study, self-reported, read once).

1. **Rules.** A PR goes to lane D if ANY rule fires; rules run before any score.

   | Rule | This repository |
   |---|---|
   | A lane-D path (above) | CODEOWNERS with required owner approval |
   | Dependencies added or major-bumped | `[dependencies]` in a `Cargo.toml`, a new crate in `Cargo.lock`; allow-listed bot patch bumps go to lane A |
   | Toolchain or build-time code | `rust-toolchain.toml`, `build.rs`, a new procedural macro |
   | Trust boundary added in the diff | `unsafe`, `extern`, FFI |
   | Sensitive areas, by path | auth, payments, privacy, crypto; migrations and persistence formats |
   | Tests weakened | a test file deleted, net assertions removed, a new `#[ignore]` |
   | New lint suppression | a new `#[allow(` or `#[expect(` |
   | Very large diff | 100 or more files (Vercel's rule), or 400 or more lines added: split it or a human reads it |
   | Unknown author or agent; evidence bundle missing or contradictory | always |

   Anyone may raise a PR's lane; only the code owner may lower it. Test weakening carries extra
   weight: within a repository, agents delete tests less often than people do (study, read once),
   so a deletion is unusual.
2. **Score.** Start with **lines added** alone: a logistic regression on that one feature matched
   or beat deep models (AUC 0.72 against 0.71, study), and every model lost accuracy on new
   repositories. Rank per repository and mark the top 5% of the PRs the rules let through as
   "would go to a human" (Meta's trial budget). Train a model only once there are a few hundred
   revert- or incident-anchored positives, on a time-ordered split, compared with the rules at the
   same review budget.
3. **Audit.** 2% of lanes A–C at random, recorded (see "Audits and statistics" below).

**Log per PR from day one:** agent and model, lane, every rule that fired, score and rank, files and
lines, test files and assertions added and removed, suppressions added, CI retries, reviewer and
outcome; then, linked back later, **reverts within 30 and 90 days, hotfix PRs that reference it,
incident links, rollbacks**. Revert-anchored labels were about 92% precise; the usual "blame the fix
back" method (SZZ) adds about one wrong label per right one (study), so don't use it.

**Kill switches, set in advance:** freeze a lane when its revert rate passes 3× the human-reviewed
baseline, on any severe escape, or when an audit finds a miss (Vercel's rule; study, self-reported).
Watch the reverse error too: the one incident in Vercel's run went through a human who approved a
PR the classifier had flagged.

## The full evidence bundle

The template writes `rust-pr-evidence/v1-lite` for the gate and `rust-pr-evidence-bundle/v1-lite`
for every required job (see [verification-stack.md](verification-stack.md)). The controller's target schema adds intent, scope,
obligations and provenance:

```json
{
  "schema": "rust-pr-evidence/v1",
  "change": { "base_tree": "…", "candidate_merge_tree": "…", "trusted_anchor": "…", "cumulative_diff": "…" },
  "policy": { "digest": "…", "obligation_manifest": "…" },
  "environment": { "rust_toolchain": "…", "checker_image": "…", "cargo_lock": "…", "configurations": [] },
  "contract": { "kind": "observational-refinement", "specification": "…", "assumptions": "…", "trusted_boundary_delta": [] },
  "obligations": [{ "id": "…", "method": "kernel-checked-proof | solver-proof | bounded | sampled", "dependency_closure": "…", "result": "proved", "bounds": null }],
  "supporting_evidence": { "api_report": "…", "differential_corpus": "…", "test_report": "…", "mutation_report": "…" },
  "execution": { "workflow": "protected-verification-workflow", "run_id": "…", "provenance": "…" }
}
```

Package it as an in-toto statement, sign it with Sigstore (GitHub artifact attestations do this on
public repositories), and verify it against SLSA rules. The controller re-derives the obligation
list itself and compares; a missing obligation, unknown result, unsupported configuration or
changed assumption is a denial.

## What humans review

| Type | What they look at | Not this |
|---|---|---|
| Semantic changes | The spec diff, with newly accepted and rejected examples side by side | The implementation diff |
| Trust-boundary changes | New assumptions, unsafe or FFI boundaries, dependencies, gate or toolchain changes | Proof text |
| Random audits | A full review of a sampled auto-mergeable PR | Hand-picked PRs |

If demand exceeds review capacity, queue the work or add reviewers. Never lower the thresholds.
The capacity rule (first response, queue cap) is in [team.md](team.md#review-capacity).

## Review policy at volume

At 1,000 PRs a day, review must be cheap where it can't be trusted and focused where it matters.
Links are in [sources.md](sources.md).

| Rule | Why |
|---|---|
| Deterministic checks block: the required `gate`, `kani` (harnesses compile), `fuzz` and `mutants` (mutants listed) jobs, and `lean` with the formal model | They give the same answer every time and cost no reviewer time |
| At most **one** AI reviewer, posting comments only, **never a required check** | Developers accepted 36.4% of AI review comments they replied to (study) and adopted 16.6% of AI suggestions against 56.5% of human ones (study); as a required check that precision blocks hundreds of good PRs a day (opinion) |
| Route humans to risky PRs by cheap metadata: paths and CODEOWNERS, size, file types, the hard exclusions above | Patch size and file types predicted the costliest agent PRs to review at AUC 0.84–0.96 (study; it predicts review cost, not defects). Start with rules, not a model |
| AI security triage is a hint, not a gate | An LLM triaging Semgrep findings reached precision 0.14 at recall 0.72 (study) |
| Anthropic's security-review action runs only on trusted PRs | Its README says it is not hardened against prompt injection, and it publishes no accuracy figures (official) |

Track the AI reviewer's acceptance rate; if it stays near the field rate, narrow its scope further.

**Focused beats broad.** In the Vela adoption (December 2026, about 40 agent-built lanes) one LLM
pass over a whole large diff never found a real defect and returned three wrong FAILs (it judged
the wrong scope). Focused reviews found every real drift: a clock read twice, a receipt branch
keyed on the wrong field, a dropped store error. What worked, now the `review-bar` skill and the
`review` subagent (`.claude/agents/review.md`):

- A strong model, from another family than the author's when one is available.
- One pass over the diff, then **one investigation per changed behavior**: the hunk, its callers,
  callees and the matching consumer, and nothing unrelated.
- A **P0 to P3 bar**: only a proven defect (a reproducer or a traced concrete input) is a finding;
  P0 and P1 block, P2 blocks only when the contract is false on inputs that really occur, P3 never.
- A **JSON verdict** a script can read: `verdict`, `findings` (id, severity, blocking, file, line,
  input, expected, actual), `notes`, `known_limits`.
- **Re-review only the earlier blocking ids**, for **at most three rounds**; after that only a P0,
  P1 or P2 with a run that fails holds the merge (the owner decides: repair, defer or re-plan), the
  rest is listed, and a new model or rewritten brief does not reset the count. Code that can lose
  data, act without a clear yes, open access or corrupt stored formats is reviewed for as many
  rounds as it takes ([landing.md](landing.md#not-lighter)).

## Ops agents

Agents that fix CI, upgrade dependencies or investigate incidents follow the same merge path:

- **Every agent change is a PR**, and it re-runs the full CI. A CI fix counts only when the whole
  workflow re-runs green, not when the failing step passes: under that rule the best model tested
  fixed 18.9% of real CI failures (study, small models only).
- **A root cause needs evidence:** log lines, metrics or a reproduction, plus what would disprove
  it. On replayed Kubernetes faults the best root-cause accuracy was 0.68–0.78, and a model often
  named the right cause without the evidence for it (study). Longer investigations added false
  causes (study).
- **Guardrails** for any tool an agent can call (guideline, Google SRE; design only, no outcome
  data): its own least-privilege identity, a dry run on every tool, rate limits and circuit
  breakers, one safety check before any production change, and a pause button that stops every
  agent action.

## Audits and statistics

With zero defects in *n* independent random audits, the 95% upper bound on the escape rate is
`1 − 0.05^(1/n)`: about 2% after 150 clean audits and 0.1% after 3,000. So audits detect
degradation; they can't certify tiny escape rates. Prevention (types, proofs, contracts) carries the
assurance. Use confidence sequences for live dashboards, keep random and targeted audits separate,
and freeze a lane on a severe escape, a verifier compromise or unexplained drift. When a service's
error budget is spent, only reverts, P0 and security fixes merge
([operations.md](operations.md#error-budget-freeze)).

## Metrics

Track from day one: share of PRs preserving contracts (the decisive number), proof breakage per PR,
proof repair success, bad-approval risk (harmful auto-merged ÷ all auto-merged), miss rate,
reverts and fix-forwards, incidents, escalations per day, queue age, CI minutes per PR, spec
coverage of changes. Never reward raw PR or token volume.
Delivery and stickiness metrics (DORA's five, revert and fix-forward rates, agent slices) are
defined in [delivery-metrics.md](delivery-metrics.md).

## After merge

Merge and deployment are separate gates: deploy only past a "last fully verified" watermark, ship
behavior changes behind flags with canary rollout and automatic rollback. The design, still to
build, is in [release.md](release.md); runtime invariant monitors are in
[operations.md](operations.md#invariant-monitor-by-replay-replay-check-not-built).

## Rollout

1. **Now:** controller-only merge rights, merge queue, default-deny policy with hard exclusions,
   lane A for allow-listed sources, random audits, and the whole policy in **shadow mode** to
   measure the contract-preserving share.
2. **Next:** spec packages for each domain, the spec-adequacy gate, signed evidence, proof caching,
   calibrated risk scores; open lane B per domain.
3. **Later:** deeper proofs for stable cores, cumulative-diff anchors, runtime monitors; grow lane B
   as contract coverage grows. Expand by change class, never by quota.

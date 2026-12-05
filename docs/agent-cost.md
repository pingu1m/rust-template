# Agent cost

**Status:** documented only: nothing in the template measures token cost yet. The budgets below
are starting values to recalibrate after the first 200 merged PRs. CI cost is in
[ci-budget.md](ci-budget.md); delivery metrics in [delivery-metrics.md](delivery-metrics.md).

## What a PR costs

**Nobody publishes a measured cost per merged PR.** What exists:

- Claude Code averages about $13 per developer per active day; 90% of users stay under $30
  (official).
- Agentic coding uses about 1,000× the tokens of code chat, and input tokens, not output, drive the
  cost (study). Runs of the same task can differ by up to 30× (study, a maximum).
- A failed attempt uses over 4× the resources of a successful one (study), and about 23% of
  studied rejected agent PRs duplicated another open PR (study).
- Prompt-cache reads cost 0.05× the input price on current Anthropic models (official), so the
  cache hit rate dominates the bill: one study cut tool-output tokens 38% and **raised** the billed
  cost 7% (study).

Our estimate from list prices (opinion, not a measurement): one attempt on a change this size is
about $1.50 on Sonnet 5.5 and $3 on Opus 5.5, so **about $2–6 per merged PR** once failed and
revised attempts count. At $100 an hour, one minute of a person's time costs about as much as a
whole PR's tokens: the first lever is fewer PRs needing a human, then fewer failed and duplicate
attempts, then token efficiency.

## Starting budgets (per merged PR, p50 / p95)

| Metric | Start | Basis |
|---|---|---|
| Token cost, all attempts, USD | $4 / $15 | the estimate above |
| Attempts per merged PR | 1.3 / 3 | failure and rejection rates (study) |
| Agent turns per attempt | 40 / 80 | capping turns at the 75th percentile cut cost 23.6% at a 71% solve rate (study) |
| CI runner-minutes | 6 / 15 | [ci-budget.md](ci-budget.md) |
| Human minutes (lanes A–C / lane D) | 0 / 20 | [trusted-merge.md](trusted-merge.md#lanes) |
| Cache-read share of input tokens | at least 85% | cache pricing (official) |

The headline metric is **cost per merged PR, including failed and abandoned attempts** (DORA's
"cost per accepted change"; guideline). Never rank agents or people by token volume.

## Guardrails

- Every headless run is capped: `--max-budget-usd 5` (2 for lane-A codemods) and `--max-turns 80`.
  Spend can pass the cap, so leave headroom; `--max-turns` has no limit by default (official).
- After two red gate runs in a row on one PR, stop, write the handoff in the plan, and re-plan
  (`AGENTS.md`); failed runs are the long, expensive ones.
- Set a per-member or per-bot spend limit, export `claude_code.cost.usage` and
  `claude_code.token.usage` through OpenTelemetry (by model and agent name; official), and alert
  when a day's spend passes twice its 7-day median (opinion).
- Show cost per merged PR next to change fail rate and rework, never alone.
- An output-trimming hook or a skill stays only if it lowers **billed cost per merged PR** in an
  A/B over at least 50 PRs: fewer tokens can cost more.

## Model routing default

Plan with the strongest model (Opus 5.5, or Claude Code's `opusplan`), implement with Sonnet 5.5,
explore read-only in a subagent on Haiku 4.5. Escalate to Opus only after a failed attempt. Changes
to `specs/`, `contracts/`, `crates/domain/src/proofs.rs`, `verification/`, type and API design and
`unsafe` review start on the strongest model; a cheaper model can fill in function bodies under the
compiler and tests. The plan file is the handoff: in one study the saving came from the cheap
handoff, not the router (study; Aider's architect/editor split reports a gain too, vendor ⚠).
Re-run a small evaluation on your own repository when models change; public leaderboards say
little about your code.

## Context

The rules are in `AGENTS.md` ("Context"). Why: performance falls as input grows (study, vendor);
repository context files did not generally raise success and added over 20% cost in one study,
while another saw faster runs with fewer output tokens (study, conflicting), so `AGENTS.md` holds
only rules an agent wouldn't infer and stays under 200 lines (`cargo xtask tidy` checks it).

## Attribution (not built)

An optional `agent` block in the evidence file (`model`, `harness`, `attempt`, `turns`, token
counts, `cost_usd`) filled from the harness's JSON output, plus the PR template's `Launched by:`
line and an `Agent:` commit trailer, so reverts and fix-forwards join back to the PR that caused
them.

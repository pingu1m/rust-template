# Delivery metrics

**Status:** nothing in the template collects these. This page says which numbers tell you whether
fast, evidence-based merging works, and how to collect them. It is a recommendation; build it when
a project ships. Links are in [sources.md](sources.md). Token cost per merged PR:
[agent-cost.md](agent-cost.md).

## DORA's five metrics

Since 2024 DORA uses five metrics in two factors (official):

| Factor | Metric | Definition |
|---|---|---|
| Throughput | Change lead time | Commit to running in production |
| Throughput | Deployment frequency | How often a service deploys |
| Throughput | Failed deployment recovery time | Time to recover from a deployment that needed immediate intervention; replaced MTTR in 2023 and excludes external failures |
| Instability | Change fail rate | Share of deployments that need immediate intervention, usually a rollback or hotfix |
| Instability | Deployment rework rate | "The ratio of deployments that are unplanned but happen as a result of an incident in production" |

- **Rework rate** was added in 2024 to test DORA's view that change fail rate stands in for
  rework. The definition says "incident", while the 2024 survey asked about unplanned deployments
  to fix a "user-facing bug": pick one and write it down.
- **Tiers are gone.** 2024 still used Elite, High, Medium and Low on the original four metrics;
  2025 replaced them with seven team profiles built on eight measures (study). Don't grade a team
  against the old tiers.
- **AI is an amplifier.** In DORA 2025 (about 5,000 respondents, about 90% using AI), AI went with
  more throughput and still more instability; the returns come from the surrounding system, not the
  tool (study; survey correlation; DORA is run by Google Cloud, which sells AI tools).
- Measure one service at a time, don't compare unlike services, don't rank teams, and don't turn
  the metrics into targets (guideline, DORA).

## Does fast merging stick?

Track four numbers a week, per service:

| Number | Counts |
|---|---|
| Change fail rate | DORA's definition above |
| Deployment rework rate | DORA's definition above |
| PR revert rate | Merged PRs later reverted ÷ merged PRs |
| Fix-forward rate | Merged PRs followed by a fix PR for them within N days (for example 14) ÷ merged PRs |

- **There is no verified magic ratio.** No source shows a revert or rework rate at which faster
  merging with less review has failed; both candidate baselines in the research were refuted.
  Watch the **trend against throughput**: if instability climbs while throughput climbs, it is not
  working.
- The only population benchmark is DORA 2025's change-fail buckets: 8.5% of teams at 0–2%, the
  largest group (26%) at 8–16%, and 39.5% above 16% (study, figures read from a secondary summary).
- Count fix-forwards as well as reverts: a fix-forward hides a failure that a revert would show.
- A library has no deployments; its revert and fix-forward rates are the whole picture.

## Roll back or fix forward

- **Roll back first.** Google: rollbacks are normal and need no justification; roll back, then
  investigate, and avoid hasty cherry-picked roll-forward fixes (official, 2017).
- **Fix forward** when the author owns it and the fix is small. Shopify lets the author choose,
  and its deploy tool stops a reverted commit from shipping alone (official, 2018 and 2020); "small"
  is our condition (opinion).

Safety nets that make speed tolerable:

| Net | Example |
|---|---|
| Canary with automated judgment | Kayenta (Google and Netflix) scores the canary and returns promote, marginal or roll back (official); Shopify canaries 5% of requests for about 10 minutes (official) |
| Staged rollout | Meta: 97% of container pipelines fully automated, released incrementally (study) |
| Evidence-gated auto-revert | Google SafeRevert reverts only with enough culprit evidence (study); the template's plan is in [ci-budget.md](ci-budget.md) |
| Error budget | Over the 4-week budget, halt all changes except P0 and security fixes (guideline, SRE Workbook) |

The deploy watermark and flag rollout are in [trusted-merge.md](trusted-merge.md) ("After merge").

## Agent work

Judge agent work at **organization level, sliced by agent and by risk lane** (the lanes in
[trusted-merge.md](trusted-merge.md)), with four groups of numbers. No source prescribes this set;
it is put together from the evidence (opinion).

| Group | Numbers | Why |
|---|---|---|
| Throughput with stability | Merged PRs next to change fail rate, recovery time, reverts and N-day fix-forwards | AI gives 20–100% more PRs at team level but also bigger PRs and more bugs (vendor) |
| Rework before merge | Revision commits after the first green run | About 45% of merged Claude Code PRs needed revision commits first (study) |
| Review health | Time to first review, PR size, share merged with no substantive review, abandonment | Reviewer abandonment is the top reason agent PRs fail (study) |
| Codebase health | Duplication, churn | AI-era copy-pasted lines rose 8.3% to 12.3% from 2021 to 2024 (vendor) |

- **Don't trust self-reports.** In METR's 2025 trial, developers felt about 20% faster and were
  19% slower (official; early-2025 tools; METR calls its 2026 follow-up data very weak evidence).
- Agent PRs merge 7 to 50 points less often than human PRs, depending on agent and dataset
  (study).
- **The biggest hole:** nobody has published a post-merge revert or incident rate for
  agent-written code. A project's own numbers are the first evidence it will have.

## How to collect them

Three event streams, kept per service, read as medians (official, Four Keys and Apache DevLake
docs):

| Stream | Fields |
|---|---|
| Changes | Commit or PR id, time |
| Deployments | Id, commit SHAs and PR numbers, finish time, planned or unplanned |
| Incidents | Id, the deployments that caused it, created and resolved times |

- Keep PR numbers on each deployment: squash merges break the commit-to-deploy link that commit
  based lead time needs.
- Google's Four Keys reference implementation is **archived** (January 2024). Apache DevLake is
  maintained and computes the other four metrics, but **not rework rate**, so every deployment
  needs its own planned or unplanned flag.
- **Collecting them:** agent commits by Claude Code's automatic `Co-Authored-By` trailer
  (`git log --format='%(trailers:key=Co-Authored-By,valueonly)'`, matched ignoring case), reverts by
  the text `git revert` writes (`This reverts commit <sha>`), and the agent and risk lane by PR
  labels the harness sets. No trailer the model writes by choice: the Linux kernel dropped its
  `Assisted-by:` tag when only about 10% of commits carried it (official). CI checks the PR title
  against Conventional Commits, because a squash merge makes it the commit subject.

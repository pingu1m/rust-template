# Engineering manual

This folder is the single source of truth for how projects built from this template are developed,
verified and merged when most code is written by AI agents. It covers the repository itself and
everything around it: GitHub settings, CI, merge policy, deeper proofs, agent tooling and rollout.

Every page says what is **in the template today** and what you **build or configure** yourself.

## Read in this order

| Page | What it answers |
|---|---|
| [onboarding.md](onboarding.md) | For people: tools, the gate, approving a spec change, reading the evidence |
| [verification-stack.md](verification-stack.md) | The guardrail pyramid: every check, what it stops, when it runs, how it is enforced |
| [domain-modeling.md](domain-modeling.md) | How to model a new domain: domain text, Event Modeling slices, choosing types, error kinds, the sandwich, deciders and their tests, process managers, evolving events |
| [functional-patterns.md](functional-patterns.md) | The eight functional techniques that make agent changes checkable, and what enforces each |
| [test-quality.md](test-quality.md) | What makes a test strong: mutation on the diff, covers on proofs, no coverage target, studies of LLM-written tests |
| [code-quality.md](code-quality.md) | Naming, smells and their lints, errors, deep vs shallow functions, comments, tests, refactoring, agent smells |
| [trusted-merge.md](trusted-merge.md) | How most PRs merge on evidence and only a few reach a human: lanes, merge controller, evidence, audits, metrics |
| [spec-governance.md](spec-governance.md) | Humans own meaning: how specs are written, validated and reviewed, and why the spec is the weak point |
| [repository-setup.md](repository-setup.md) | The GitHub and identity settings a new project must configure (not possible from inside the repo) |
| [ci-budget.md](ci-budget.md) | Keeping verification fast and affordable at high PR volume |
| [delivery-metrics.md](delivery-metrics.md) | Which delivery numbers show whether fast merging sticks, for people and agents, and how to collect them |
| [deeper-verification.md](deeper-verification.md) | When and how to add Verus, Aeneas → Lean, Lean oracles, simulation, fuzzing, Miri and concurrency checks |
| [agent-setup.md](agent-setup.md) | Skills, MCP servers, hooks, parallel agents and model routing |
| [security.md](security.md) | The agent threat model, the Rule of Two, secrets and supply-chain controls |
| [agent-cost.md](agent-cost.md) | What an agent PR costs, the budgets, the caps and model routing |
| [team.md](team.md) | Roles, ownership, review capacity, on-call and keeping your skills |
| [landing.md](landing.md) | What it takes to land a change: the time budget, one full gate, the slow lane, review rounds, owner approval, test rules |
| [dev-flow.md](dev-flow.md) | The `just` commands every project shares: lint-fast, test (the stamp), test-slow, review, release, deploy with health check and automatic rollback, status, logs, rollback, host init; exit codes and the host profile |
| `docs/prototype-flow.md` (projects made with `delivery` prototype; here, the reference) | The prototype flow: no external CI, the author reviews their own change, the dev build and the deployed build each used once for real; when to leave it |
| [library.md](library.md) · [adr/0003](adr/0003-library-kind.md) | When the project is a published crate: the public API as a contract, semver, MSRV, Cargo features, docs, library CI and releasing (`kind: library` in Copier; the API snapshot and release flow are next) |
| [release.md](release.md) | Release and deploy: the SBOM, the container image, the verified watermark (built); flags, canary and rollback (not built) |
| [persistence.md](persistence.md) | The PostgreSQL event store, event versioning, projections and migrations (built); backups (not built) |
| [operations.md](operations.md) | Telemetry, error codes, paging, runbooks, ops agents and the error-budget freeze |
| [slo.md](slo.md) · [postmortem-template.md](postmortem-template.md) | SLOs and burn-rate alerts; the postmortem form |
| [upgrade-cadence.md](upgrade-cadence.md) · [template-sync.md](template-sync.md) | How often dependencies, the Rust toolchain, actions and the template move; the monthly `copier update`; adopting the template in an existing repository |
| [large-scale-change.md](large-scale-change.md) | Migrations across many files: ban rules, ratchets for old debt, moving rules behind a frozen oracle, parallel lanes, sharding, deprecation |
| [refinements-2026-12.md](refinements-2026-12.md) | What a full adoption by a 486,000-line repository changed in the template, and what it left alone |
| [sources.md](sources.md) | The research behind all of this: key numbers, studies and links |
| [adr/](adr/) | Architecture decisions and the ADR template |
| [../plans/README.md](../plans/README.md) | Plan files for multi-crate work |

## Lifecycle map

Every stage of a project's life, the page that covers it here, and how far the template goes.
**Covered**: documented and applied in the repository. **Documented only**: the docs describe it,
nothing runs it. **Not built yet**: neither; you build it. The three sibling templates carry the
same rows.

| # | Stage | Where | Status |
|---|---|---|---|
| 1a | Choosing a template | [README.md](../README.md#which-template), the API contract in `contracts/api/` | Covered: which template, and one API contract both backends generate byte for byte and the frontend consumes |
| 1b | Bootstrapping (rename, replace the example domain, keep guardrails) | [repository-setup.md](repository-setup.md#starting-a-new-project), [template-sync.md](template-sync.md), `copier.yml`, `decider-core` skill | Covered: `copier copy` fills the name and owner and asks `formal_model` (Lean model and Aeneas, default off) and `delivery` (gated, the default, or prototype: no external CI, author review, two real runs), `cargo xtask rename` renames the example domain, the spec PR merges as a draft, then a checklist; the `generated-project` CI job keeps a fresh project green for every pair of those answers; no tagged template release yet |
| 1c | Onboarding a human and an agent | [onboarding.md](onboarding.md), `AGENTS.md`, [team.md](team.md#keeping-your-skills) | Covered; no first-session agent prompt |
| 2a | Spec format and governance | [spec-governance.md](spec-governance.md), `specs/`, `specs/_template.md`, `contracts/`, `cargo xtask spec-evidence`, `cargo xtask spec-ears`, `spec-interview` and `spec-review` skills | Covered: spec-evidence and spec-ears gates, pending rows for changing an approved spec; the spec-adequacy gate is documented only; the spec skills have no eval |
| 2b | Request → spec → plan | [spec-governance.md](spec-governance.md#from-request-to-pr), `.github/ISSUE_TEMPLATE/`, [plans/README.md](../plans/README.md), `write-plan` skill | Covered: issue form, triage table, plan convention with a path check and plan tiers (`cargo xtask plan-tier` checks cheap-tier plans) |
| 3a | ADRs | [adr/](adr/), `docs/adr/0000-template.md`, `AGENTS.md` (triggers) | Covered: template, triggers, CODEOWNERS; no ADR shape check |
| 3b | Domain modeling | [domain-modeling.md](domain-modeling.md), [functional-patterns.md](functional-patterns.md), `decider-core` skill, `cargo xtask layers`, [ARCHITECTURE.md](../ARCHITECTURE.md#where-non-event-sourced-code-goes) | Covered |
| 3c | Event-sourcing evolution (versioning, upcasting, snapshots, projections) | [persistence.md](persistence.md#event-versioning-and-upcasters), [functional-patterns.md](functional-patterns.md#event-sourcing-pitfalls-reported-from-production), `contracts/events/` | Covered: `event_version`, a pure upcaster, an append-only golden corpus and a projection with its checkpoint; no snapshots (streams are short) |
| 4a | Agent rules, hooks, permissions, skills | `AGENTS.md`, [agent-setup.md](agent-setup.md), `.claude/`, `.agents/skills/`, `cargo xtask skill-eval` | Covered; the agent runs of the skill eval are by hand; `incident-rca`, `spec-interview`, `spec-review` and `write-plan` have no eval; one implementer subagent per tier in `.claude/agents/` |
| 4b | Parallel agents / worktrees | [agent-setup.md](agent-setup.md#parallel-agents) | Documented only: no overlap check |
| 4c | Context management | `AGENTS.md` (Context), [agent-cost.md](agent-cost.md) | Documented only; tidy keeps `AGENTS.md` under 200 lines |
| 5 | Testing and verification layers | [verification-stack.md](verification-stack.md), [test-quality.md](test-quality.md), [deeper-verification.md](deeper-verification.md), [adr/0002](adr/0002-formal-model-opt-in.md) | Covered: store laws and the simulation also run against PostgreSQL (`store-integration`); Kani in every project, the Lean model and Aeneas only with `formal_model`; no load tests |
| 6 | Review and merge (incl. trusted lanes) | [trusted-merge.md](trusted-merge.md) | Documented only: PR template, CODEOWNERS and the signed evidence bundle run; lanes, routing rules, merge controller and audits do not |
| 7 | CI and merge queue | [ci-budget.md](ci-budget.md), [repository-setup.md](repository-setup.md), `.github/workflows/` | Covered |
| 8a | Dependencies and licences | [repository-setup.md](repository-setup.md#toolchain-and-supply-chain), [upgrade-cadence.md](upgrade-cadence.md), `deny.toml` | Covered: `cargo deny` (licences, advisories, sources), `renovate.json` with a 3-day wait (the app is installed per repository); Cargo's own cooldown waits for a stable release |
| 8b | SBOM, signing, provenance | [verification-stack.md](verification-stack.md#the-evidence-file), [release.md](release.md#packaging-provenance-and-sbom) | Covered: signed evidence (SLSA Build L2), an attested CycloneDX SBOM per run, and a container image built with provenance and an SBOM |
| 8c | Secrets scanning | [security.md](security.md#the-controls), [repository-setup.md](repository-setup.md#checklist-for-a-new-project) | Covered: gitleaks in CI; push protection is a repository setting |
| 8d | Prompt injection / agent tool risk | [security.md](security.md) | Covered: threat model, lane-D agent config, invisible-character check, zizmor; the sandbox is set up per machine |
| 9 | Release and deploy | [release.md](release.md), [dev-flow.md](dev-flow.md), `Dockerfile`, `.github/workflows/verify-main.yml` | Partly built: `just release` and `just deploy` (tag, per-host deploy, health check, automatic rollback), the image and the `verified` watermark; no canary |
| 10 | Persistence and data | [persistence.md](persistence.md), `crates/store-pg/`, `migrations/` | Covered: a PostgreSQL store, append-only migrations linted by squawk; no backups or restore drill |
| 11 | Observability and operations | [operations.md](operations.md), [slo.md](slo.md), `ops/slo.yaml`, [postmortem-template.md](postmortem-template.md), `incident-rca` skill | Partly built: OTLP telemetry, the error-code table with its test, `replay-check`; no alerts (nothing is deployed) |
| 12a | CI time and compute cost | [ci-budget.md](ci-budget.md) | Covered |
| 12b | Runtime performance | [slo.md](slo.md) | Not built yet: a latency SLI placeholder in `ops/slo.yaml`; no benchmarks |
| 12c | Agent token cost | [agent-cost.md](agent-cost.md) | Documented only: nothing collects cost |
| 13 | Documentation upkeep | `cargo xtask tidy`, `xtask/src/agent_settings.rs`, `AGENTS.md` ("the code wins") | Covered: paths in docs and plans exist; no check that `AGENTS.md` commands match `ci.yml` |
| 14 | Delivery metrics and improvement loop | [delivery-metrics.md](delivery-metrics.md) | Documented only: nothing collects them |
| 15 | Maintenance and evolution | [upgrade-cadence.md](upgrade-cadence.md), [template-sync.md](template-sync.md), [large-scale-change.md](large-scale-change.md) | Partly built: Copier with a twin check; no tags, codemod folder or shared-docs check |
| 16 | Team and process | [team.md](team.md) | Documented only: one owner for every path |

## The idea in one paragraph

Agents now write far more changes than people can read. The answer is to change what needs a
human: people approve **meaning** (a small set of stable specs, contracts and trust boundaries), and
machines check **conformance** on every change (types, lints, properties, contracts, proofs,
mutation scores), with the result recorded as evidence bound to the exact commit. A change that
keeps the approved contracts can merge on that evidence; a change to the contracts, or one the
evidence can't cover, goes to a human or waits. How many PRs end up needing a person depends on how
many change meaning, which is the first thing to measure.

## Keeping this manual current

This template repository is the canonical copy. A project created from it gets a snapshot; when the
template improves, compare and pull the relevant pages. Record significant changes to the approach
as ADRs here first.

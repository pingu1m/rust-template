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
| [sources.md](sources.md) | The research behind all of this: key numbers, studies and links |
| [adr/](adr/) | Architecture decisions |

## Lifecycle map

Every stage of a product's life, the page that covers it here, and how far. **Covered**: documented
and applied in the repository. **Documented**: the page describes it, nothing in the repository does
it. **Thin**: a few sentences or a partial mechanism. **Not covered yet**: nothing. The rows are the
same in all three sibling templates.

| # | Stage | Here | Where |
|---|---|---|---|
| 1a | Choosing a template | Covered | [`README.md`](../README.md) "Which template?" |
| 1b | Starting a new project from the template | Covered | [repository-setup.md](repository-setup.md#starting-a-new-project) |
| 1c | Onboarding a human and an agent | Covered | [onboarding.md](onboarding.md), [`AGENTS.md`](../AGENTS.md) |
| 2a | Spec format and governance | Covered | [spec-governance.md](spec-governance.md), `specs/`, `contracts/`, `cargo xtask spec-evidence` |
| 2b | Request → spec → plan | Thin | [agent-setup.md](agent-setup.md) "Planning non-trivial work"; no issue template or plan convention |
| 3a | Design decisions (ADRs) | Thin | [adr/](adr/); one ADR, no template |
| 3b | Domain modeling | Covered | [functional-patterns.md](functional-patterns.md), the `decider-core` skill, `cargo xtask layers` |
| 3c | Event evolution (versions, upcasting, snapshots, projections) | Documented | [functional-patterns.md](functional-patterns.md#event-sourcing-pitfalls-reported-from-production); no versioned events yet |
| 4a | Agent rules, hooks, permissions, skills | Covered | [agent-setup.md](agent-setup.md), `.claude/`, the `decider-core` eval |
| 4b | Parallel agents and worktrees | Documented | [agent-setup.md](agent-setup.md#parallel-agents) |
| 4c | Context management | Thin | [agent-setup.md](agent-setup.md) |
| 5 | Testing and verification | Covered | [verification-stack.md](verification-stack.md), [test-quality.md](test-quality.md), [deeper-verification.md](deeper-verification.md) |
| 6 | Review and merge | Documented | [trusted-merge.md](trusted-merge.md); applied: PR relation, CODEOWNERS, signed evidence bundle of every required job; the merge controller and lanes are not built |
| 7 | CI and merge queue | Covered | [ci-budget.md](ci-budget.md), [repository-setup.md](repository-setup.md), `.github/workflows/` |
| 8a | Dependencies and licences | Covered | `deny.toml`, [repository-setup.md](repository-setup.md#toolchain-and-supply-chain); the cooldown waits for stable Cargo support |
| 8b | SBOM, signing, provenance | Thin | attestations on the evidence files; no SBOM |
| 8c | Secret scanning | Not covered yet | — |
| 8d | Prompt injection and agent tool risk | Thin | [repository-setup.md](repository-setup.md), [trusted-merge.md](trusted-merge.md); no threat model |
| 9 | Release and deploy | Thin | principles in [trusted-merge.md](trusted-merge.md) and [delivery-metrics.md](delivery-metrics.md); no packaging, environments or rollout |
| 10 | Persistence and data | Not covered yet | in-memory store only |
| 11 | Observability and operations | Not covered yet | — |
| 12a | CI time and compute cost | Covered | [ci-budget.md](ci-budget.md) |
| 12b | Runtime performance | Not covered yet | — |
| 12c | Agent token cost | Not covered yet | — |
| 13 | Keeping docs true | Thin | `cargo xtask tidy` checks every path named in `AGENTS.md` and `docs/`; nothing checks that the three siblings' shared pages match |
| 14 | Delivery metrics and improvement | Documented | [delivery-metrics.md](delivery-metrics.md) |
| 15 | Maintenance and template upgrades | Thin | "Keeping this manual current" below; no sync mechanism |
| 16 | Team roles and process | Thin | [onboarding.md](onboarding.md), [agent-setup.md](agent-setup.md#keeping-your-own-rust-skills); no roles beyond one owner |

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

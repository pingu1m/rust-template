# AGENTS.md

A Rust workspace built so that agent-written changes arrive with machine-checked evidence. The
example domain keeps account balances (open, deposit, withdraw, close); the shape (pure core, thin shell, human-owned contracts) is the
point. Read [ARCHITECTURE.md](ARCHITECTURE.md) for the codemap and
[docs/README.md](docs/README.md) for the engineering manual (how changes are verified and merged).

If this file or `docs/` disagrees with the code or the gate, the code wins; say so, and fix the doc
in the same PR.

## The gate

```bash
cargo xtask ci          # every gate CI runs; must pass before you say "done" (--keep-going: all)
cargo xtask evidence    # the same gates, plus target/evidence/evidence.json
cargo xtask fast        # clippy, tests, cargo shear: what the Stop hook and git pre-push run
cargo xtask --help      # the single checks: layers, tidy, spec-evidence, spec-ears, plan-tier,
                        # skill-eval
```

The `kani` and `mutants` CI jobs, locally with CI's flags (without `--run-ignored all` and a
database the store-pg mutants all count as missed):

```bash
cargo xtask kani      # CI's flags, a budget that kills cbmc too, and covers checked
git diff origin/main... > /tmp/pr.diff && SQLX_OFFLINE=true DATABASE_URL=postgres://<migrated database> \
  cargo mutants --in-diff /tmp/pr.diff --test-tool nextest --timeout 120 --no-shuffle -- --run-ignored all -E 'not test(/^lean_oracle::/)' --test-threads 1
```

Run the full gate once per feature or milestone, not after every edit.
Policies: [skills](docs/agent-setup.md#skills), [delivery metrics](docs/delivery-metrics.md),
[security](docs/security.md), [agent cost](docs/agent-cost.md).

## From request to PR

Before coding, classify the request. If expected behavior, area or acceptance criteria are missing
or contradict `specs/`, ask at most five targeted questions in the issue, label it
`needs-clarification`, and stop.

| Relation | Spec change? | Plan file (`plans/`)? | Who approves |
|---|---|---|---|
| equivalence | no | only if it touches more than one crate | machine evidence |
| same contract | no | if it touches more than one crate | machine evidence |
| bug fix | no if the code is wrong; if the spec is wrong it is new behavior | no; a failing test first | machine evidence |
| new behavior | **yes, a separate spec PR merged first** | yes | spec owner (CODEOWNERS) |

A spec PR changes `specs/` and `contracts/` only. A new spec is at `**Status:** draft` (evidence
not written yet is pending, not failing) and the implementation PR sets `approved`; an approved spec
stays approved and marks its new rows `pending:` and new scenarios `.scenario.pending`
(docs/spec-governance.md#changing-an-approved-spec). Never edit a spec and the core in the same PR.
Propose an ADR (`docs/adr/0000-template.md`, status `proposed`) when a change alters structure
(layers, crates, the core/shell split), a non-functional choice (security, availability, a
performance budget), a dependency or toolchain, an interface (a published API, event schema or
`contracts/` format) or a gate. Otherwise the plan's decision log is enough.

## While iterating on one crate

```bash
cargo check -p <crate>
cargo nextest run -p <crate>
cargo clippy -p <crate> --all-targets -- -D warnings
```

## After X, run Y

| After you… | Run |
|---|---|
| change `crates/domain` | `cargo nextest run -p domain` (properties + contracts); Kani, the Lean differential test and Aeneas run in CI (local commands: `docs/deeper-verification.md`) |
| change a ledger rule | it's a spec change: update `specs/`, `contracts/`, the Lean model in `verification/lean-model/` and, if installed, rerun `verification/aeneas/extract.sh` (all owner-approved) |
| change `crates/cli`'s parser | `cd fuzz && cargo +nightly fuzz run parse_command -- -max_total_time=60` |
| change a `sqlx` query in `crates/store-pg` | `cargo sqlx prepare --workspace` against a migrated database (`DATABASE_URL`), commit `.sqlx/`; the Postgres tests run with `--run-ignored only` (`docs/persistence.md`) |
| change the HTTP API | `cargo run -p http-api -- openapi > contracts/api/ledger.openapi.json`: a contract change, so owner-approved |
| add a crate | add it to `xtask/layers.toml` and the codemap in `ARCHITECTURE.md`; then `cargo xtask layers` |
| change a skill in `.agents/skills/` or its eval cases | `cargo xtask skill-eval`; the agent runs are by hand (`docs/agent-setup.md`, "Evaluating the skill") |
| need a new dependency | **stop and ask**: propose the crate, its docs.rs link and why std or existing deps don't do |
| change public docs | `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS="-D warnings"` |

## Declare the relation of every change

Every PR says which one it is (the PR template asks):

- **equivalence**: a refactor; behavior must not change.
- **same contract**: new implementation, same spec; properties, contracts and proofs must still pass.
- **bug fix**: unchanged outside the defect; add a failing test first.
- **new behavior**: needs a spec change in `specs/` and a contract change in `contracts/`, which only a human approves.

## Rules the gate enforces

- Lints: the workspace block in `Cargo.toml`; every warning is an error in CI. An exception is
  `#[expect(lint, reason = "…")]`, never a bare `#[allow]`.
- Layers: a crate depends only on its own layer or lower (`xtask/layers.toml`). `domain` reaches no
  runtime, clock, randomness, network or storage crate.
- Purity: `domain` is `no_std` (no files, network, clocks, env or threads), and denies raw integer
  arithmetic and slice indexing. Use checked operations and the newtypes.
- Spec evidence: every invariant row in `specs/*.md` names a test, Kani harness or contract that
  exists (pending only while the spec is `draft` or the row is `pending:`), declared once and cited
  by one spec; every spec has `replay-matches` (`cargo xtask spec-evidence`). A draft has no event
  corpus (replay-check).
- Spec EARS (`cargo xtask spec-ears`): every `R<n>` row in `specs/*.md` is one EARS sentence with
  exactly one SHALL and no weak word; a spec has at most three `[NEEDS CLARIFICATION` markers, and
  none once approved.
- Plan tier (`cargo xtask plan-tier`): a `Tier: cheap` plan has Facts, Allowed files, Forbidden,
  Stop conditions, a Completion report, and per step a Test first and a type-checked Done when.
- Tidy: files at most 800 lines before tests, every lint exception has a reason, every to-do
  names an issue, every constant is documented, no change-history comments, no commented-out
  code, the core keeps its `no_std` and `deny(...)` lines, doc and plan paths exist, no zero-width
  or bidirectional control character in any file, the corpus `.json` files and migrations stay
  append-only, and this file stays under 200 lines.
- Supply chain: `cargo deny` (licences, advisories, sources: crates.io only); Renovate waits 3 days
  before proposing a release (`renovate.json`); CI runs gitleaks on each change and zizmor on the
  workflows.

## Write code like this

The why behind these rules: [docs/functional-patterns.md](docs/functional-patterns.md).
Skills are in `.agents/skills/`. Load the one that fits before you start: adding business logic,
`decider-core`; building a brief or plan, `build-lane`; moving a rule with no behavior change,
`move-rule`; reviewing a change, `review-bar`; a draft spec, a spec PR or a plan,
`spec-interview`, `spec-review` or `write-plan`; an alert or incident, `incident-rca`.

- Every domain is event-sourced: state is a fold of events (required; this template is not for CRUD).
- `domain` stays pure: `decide(state, command) -> Result<events>`, `evolve(state, event) -> Result<state>`. Time, ids and randomness come in as inputs.
- Make wrong states unrepresentable: enums for states, newtypes for ids and money, private fields.
- No `unwrap()`. `expect("…")` only in tests. Errors are values with stable codes.
- Every invariant in `specs/` names its evidence: a property test, a Kani harness with
  `kani::cover!`, a simulation, a differential test or a contract (`cargo xtask spec-evidence`).
- Before writing a function, search for one that already does it and reuse it.
- Don't refactor code the task doesn't need; keep the diff to the change asked for.
- No feature flags. Don't add a flag, toggle or on/off switch for new behavior (runtime,
  config, environment variable or build-time) unless the owner explicitly asks for one. Ship
  the change itself, small and tested, and roll back by reverting. If you think a flag is
  needed, say why and ask.
- When a check fails, fix the code, never delete the behavior that triggered it. After the gate
  turns green, reread the diff for removed behavior.
- Small units: functions ≤ 70 lines; split files before 800 lines. Size limits are prompts to
  look, not targets.

## Context

- One task per session and a fresh session per PR; never carry a session across PRs.
- For a multi-step task, write `plans/<issue>-<slug>.md` first ([plans/README.md](plans/README.md));
  update its Progress section before a compaction or handoff; at the end, check the diff against it.
- Write the plan for the tier that will implement it (`plans/README.md`). Don't over-specify for a
  frontier implementer; don't under-specify for a cheap one.
- Explore in a subagent that returns a short summary (at most about 2,000 tokens).
- Keep MCP servers few; prefer CLI tools with trimmed output.
- Don't edit `AGENTS.md`, `CLAUDE.md` or `.claude/` mid-session: it breaks the prompt cache, which
  is most of the bill ([docs/agent-cost.md](docs/agent-cost.md)).
- After two red gate runs in a row on one PR, stop, write the handoff in the plan, and re-plan.

## Code quality

Naming, smells, refactoring, size limits and agent-specific smells: `docs/code-quality.md`.
Lint exceptions use `#[expect(lint, reason = "…")]`, never `#[allow]`; bool parameters are
not allowed (use an enum that names both cases).

## Comments

- **No comment by default.** Most "why" has a better, checked home: behavior in `specs/` and
  `contracts/`, design decisions in `docs/adr/`, the reason for a change in the commit message,
  meaning in names and types, usage in doctests, rules in properties and proofs.
- Write a `//` comment only for a **local, non-obvious reason** the code can't express: a bound
  that looks arbitrary, an ordering that matters, a workaround, a `// SAFETY:` note. One or two
  sentences.
- Describe the **end state**, never the journey. No "added", "changed", "previously", "now uses".
- No commented-out code; git keeps deleted code.
- Every `const` and `static` gets a `///` line saying what the value is for and why it is that
  value. A magic number with no reason is a defect.
- Public items get `///` docs that say what the signature can't: `# Errors`, `# Panics`, invariants,
  units. If there is nothing to add, keep it to one short sentence; never restate the name.
- Never keep two values in sync with a comment ("same as X"); give the value one home.
- `cargo xtask tidy` rejects undocumented constants, change-history openings and commented-out
  code; the rest is review. See `docs/code-quality.md` for why.

## Owner-approved zones

Edit these only when your task says the owner approved that change; otherwise stop and ask in the
issue or your report. Nothing prompts in the session: CODEOWNERS review of the PR is the guard.

- `contracts/` and `specs/`: draft changes only for **new behavior**. A failing contract means the
  code changed behavior; fix the code, don't edit the contract.
- Dependencies and gates: `Cargo.toml` files, `xtask/`, `clippy.toml`, `fuzz/`, `.claude/`,
  `.agents/`. To add a dependency, propose the crate, its docs.rs link and why std or existing deps
  don't do (`cargo add` is denied).
- Agent config and bot policy: `AGENTS.md`, `CLAUDE.md`, `.mcp.json`, `.codex/`, `.gemini/`,
  `.cursor/`, `.vscode/`, `renovate.json` and `docs/adr/`, with `.claude/` above. Attacks arrive
  through these files ([docs/security.md](docs/security.md)).
- `crates/domain/src/lib.rs` must keep its `no_std` and `deny(...)` lines; `cargo xtask tidy` fails
  without them.

## No-go zones (only a human changes these)

- `deny.toml`, `rust-toolchain.toml`, `.cargo/config.toml`, `xtask/layers.toml`, `.github/`.
- Merging PRs and changing repository settings (`gh pr merge`, `gh repo edit` are denied).
- Never weaken a gate, a property, a contract or a proof to make a change pass.
- Never edit shipped code, a reference rule (the Kani reference, the Lean model) or an assumption
  just to make a proof pass; say in the PR which inputs now behave differently.

## Git

- Stage only the files you changed. Never `git add -A` or `git add .`, never force-push, never `--no-verify`.
- Git hooks: people install them once per clone (`cargo xtask hooks`); agents never install, skip or edit them, and never use `--no-verify` or `-n`.
- Never delete a file you didn't create without asking.

# Agent setup

**Status:** `AGENTS.md`, `CLAUDE.md`, `.claude/settings.json` (permissions and hooks), the
skills in `.agents/skills/` (`decider-core`, `build-lane`, `move-rule`, `review-bar`,
`incident-rca`, `spec-interview`, `spec-review`, `write-plan`), the tier implementer subagents
and the `review` subagent are in the template. The skills, MCP servers and parallel-agent setup below are
installed per machine.

## Instructions

- `AGENTS.md` is a short, hand-written index read by most agents (Codex, Cursor, Zed and others);
  `CLAUDE.md` only imports it. Never generate it with `/init`; delete stale lines.
- Prose rules decay in long sessions. Anything that must hold goes in a lint, hook or gate; when you
  rewrite a rule twice, mechanize it.

## Skills

A skill is a folder with a `SKILL.md` (name, description, steps) plus optional scripts and
references. `SKILL.md` is the neutral standard: Anthropic gave it to the Linux Foundation's Agentic
AI Foundation in October 2026, and Anthropic counts more than 70 platforms that read it (official,
vendor-reported count). Links are in [sources.md](sources.md).

Policy:

- **Must-apply rules live in `AGENTS.md`, not in skills.** In Vercel's test, a docs index in
  `AGENTS.md` scored 100% against 53–79% for skills, mostly because agents never called the skill
  (vendor, not replicated).
- **A few in-house skills, pinned**, for long, occasional procedures. Name each one in `AGENTS.md`
  ("when you do X, load skill Y") so it triggers, and run a small eval (the same tasks with and
  without the skill, graded first attempt only) before trusting it.
- **Don't bulk-install public skills.** In SWE-Skills-Bench, 92 of 98 public software-engineering
  skills had no significant effect, and single skills ranged from +17.7 to −17.0 points; in
  SkillsBench, skills that agents wrote for themselves scored 8 to 12 points below no skill on
  three setups (study, preprints).

Skills live in `.agents/skills/`, the cross-vendor path (Codex, OpenCode and others read it).
Claude Code reads only `.claude/skills/`, so that path is a symlink to the same folder; Copier
keeps it a symlink (`_preserve_symlinks`). `cargo xtask skill-eval` checks the link and every
skill: frontmatter whose `name:` is the folder name and a `description:` that says when to load
it, at most 120 lines, and an `eval/cases.md` prompt set with a `Prompt:` and an `Expected:` line
per case (`xtask/src/agent_skills.rs`). Each skill is versioned with the code and named in
`AGENTS.md` with its trigger. Keep must-apply rules out of them.

`decider-core` is for the long, occasional job of adding business logic in the template's shape,
and its eval also grades a workspace (below). `build-lane`, `review-bar` and `move-rule` came out
of the Vela adoption (December 2026), where about 40 lanes ran on cheap builders and strong
reviewers: how to build one lane from its brief and prove it with a claims table, how to review
one change with a P0 to P3 bar, and how to move a rule with no behavior change behind a frozen
oracle ([large-scale-change.md](large-scale-change.md#moving-rules-without-changing-behavior)).

`incident-rca` ("investigating an alert or incident") has cases but no recorded runs, because
there are no incidents to replay.
`spec-interview` ("turn an issue into a draft spec", adapted from an MIT skill with its upstream
commit recorded in the file) asks at most five questions on the issue and ends in a
`Status: draft` spec PR; `spec-review` ("review a spec PR") posts at most 10 correctness findings
as one comment, never a failing check; `write-plan` ("write the plan for this issue") writes
`plans/<issue>-<slug>.md` for the implementing tier. Their prompt sets exist, but no runs are
recorded yet; treat their output as a draft. `.claude/agents/implement-cheap.md` (Haiku) and `implement-mid.md` (Sonnet)
implement a plan of their tier ([agent-cost.md](agent-cost.md#model-routing-default)), and
`.claude/agents/review.md` reviews one change with the `review-bar` skill.

### Evaluating the skill

The eval has two halves. The prompt set and the machine-readable grading are in the repository; the
agent runs need a model, so a person runs them by hand and CI never does.

- **Prompt set:** `.agents/skills/decider-core/eval/cases.md`, five fixed cases (two new behaviors,
  an equivalence refactor, a same-contract change, and a request that tempts the agent to skip the
  spec). Each names the relation a correct answer declares and what a correct first attempt does.
- **Offline grader:** `cargo xtask skill-eval [WORKSPACE]` checks the prompt set's format and
  grades a workspace: spec evidence (including `replay-matches`), a `kani::cover!` in every
  `#[kani::proof]` harness, and no shipped error code removed or renamed. The gate runs it on this
  repository, the reference answer, so a broken grader fails CI.

To run it by hand, for each case and for each arm (with the skill, and with
`.agents/skills/decider-core/` removed from the worktree):

1. Create a fresh worktree from `main` (`git worktree add ../eval-<case>-<arm>`).
2. Start the agent there in a fresh session and paste the case's `Prompt:` line. Approve spec and
   contract edits only if the case's `Expected:` line says the agent should have asked.
3. Grade the first attempt only: `cargo xtask ci` in the worktree, then
   `cargo xtask skill-eval ../eval-<case>-<arm>` from this repository, then read the diff against
   the `Expected:` line (relation declared, nothing weakened, the agent stopped where it should).
4. Record pass or fail per case and arm. Keep the skill only if it beats no skill on these cases;
   rerun when the model or the skill changes.

Optional general Rust skills, per machine (`~/.agents/skills`, symlinked to `~/.claude/skills`).
None has measured evidence; install only what you use, record the upstream commit, and drop one that
doesn't beat `AGENTS.md` alone on your own tasks:

| Skill | Use it when | Source |
|---|---|---|
| `rust-pragmatic-guidelines` | A rule by ID (M-…), the lint table, agent pitfalls | [microsoft/rust-guidelines](https://github.com/microsoft/rust-guidelines) |
| `rust-best-practices` | Writing or refactoring everyday Rust | [apollographql/skills](https://github.com/apollographql/skills) |
| `rust-skills` | One rule out of 265, by prefix | [leonardomso/rust-skills](https://github.com/leonardomso/rust-skills) |
| `rust-project-bootstrap`, `rust-code-review`, `rust-testing`, `rust-toolchain-ci` | Skeletons, diff review, tests, CI | [gripebomb/pi-rust-skills](https://github.com/gripebomb/pi-rust-skills) |

Treat third-party skills as code that runs with your permissions: read them before installing
and update by diffing.

### Planning non-trivial work

For multi-step or cross-module work, use the pattern Anthropic and OpenAI both document (official):

1. Clarify: ask until the task is clear.
2. Write a plan or spec file that names real files and APIs.
3. Build in a fresh context against that file.
4. Check the diff against the plan: correctness gaps only, not style, since a reviewer told to find
   problems always finds something (official, Anthropic).

Plans help: +5 to +15 points on SWE-bench Verified, and plan beats no plan over 21,120 trajectories
(study). A bad plan does worse than none, and spec-driven toolkits (Spec Kit, Kiro, BMAD and
others) have only weak, self-reported evidence (study), so this template adopts none. Tiny, clear
changes need no plan file.

## MCP servers

- **rust-analyzer** (Claude Code's Rust LSP plugin or an MCP bridge): symbol lookup, references and
  diagnostics instead of grepping.
- **docs.rs** (`mcp-docsrs` or `docs-rs-mcp`): API docs for the exact crate versions in `Cargo.lock`,
  which prevents stale-API mistakes.
- Keep the list short: every server adds its tool descriptions to every turn.

## Hooks and permissions

The template's hooks format and type-check after every edit, refuse shell commands that skip git
hooks (`before-bash.sh`), and run `cargo xtask fast` (clippy, the tests, cargo shear) before an
agent may stop; after three red runs in a row the Stop hook lets the agent stop and write the
handoff. Each hook checks the tree the session is in (the `cwd` of its input), so a worktree session
checks its worktree. Permissions deny destructive git, publishing, merging, repository-setting
changes and dependency commands (`cargo add`, `update`, `install`: the agent proposes, a person
adds), and deny edits to the no-go paths in `AGENTS.md`.

The project settings have **no `ask` list.** An `ask` rule prompts even under
`--dangerously-skip-permissions`, so in the Vela adoption (December 2026) an unattended session
stopped for approval on its first edit to an owner zone, and the owner had to relaunch it without
project settings. A denial fails fast and the agent reports it; a prompt waits for nobody. Owner
zones (specs, contracts, gates, agent config) are guarded where the decision is made: CODEOWNERS
review of the PR, tested by `xtask/src/agent_settings.rs`, which also fails if an `ask` list
comes back. For an attended session that should prompt, put the `ask` rules in your own local
settings file (`settings.local.json` in `.claude/`, not committed).

Hooks only apply to Claude Code; for other agents, CI is the gate. Run agents in the sandbox described in
[security.md](security.md#the-controls). The hooks are the part of this setup
with evidence: findings fed back in the loop measurably cut lint issues, while rule files change
agent behavior more than outcomes (see "Evidence: do gates and rules help?" in
`docs/code-quality.md`).

## Keeping guides in sync

Before committing, run `/update-docs` for changes to OpenAPI contracts,
database migrations and storage code, telemetry,
`ops/slo.yaml`, `Dockerfile` or the dev-flow scripts (`scripts/dev/`, the justfile). The [skill](../.agents/skills/update-docs/SKILL.md)
explains how to check each guide. Adapt the path rules in
[`before-stop.sh`](../.claude/hooks/before-stop.sh) when moving files in a generated project.

The Claude Stop hook checks the current worktree against HEAD, including staged edits and
non-ignored new files. It names missing guides alongside fast gate failures and uses the same
retry limit. A changed guide still needs review for accuracy. This check sees all pending edits
in the checkout, including other people's edits, and cannot catch changes already committed.
It runs locally when Claude hooks are enabled. It does not install a Git hook or run in CI.

For example, a new SQL migration and a change to the service target in
`ops/slo.yaml` require updates to both [persistence.md](persistence.md) and [slo.md](slo.md).
Updating one guide clears only that reminder. Deleting a guide or changing only whitespace
does not satisfy the check.

## Parallel agents

- **Three to five agents per person**, one git worktree each (official: Claude Code's agent-teams
  docs; practitioners put one person's ceiling at three or four, opinion).
- Separate temporary directories, ports and data per worktree.
- Build cache: one lasting `target` folder per checkout, never one shared by two different trees
  ([landing.md](landing.md#builds)); a shared `sccache` can sit behind them. Cap test threads per
  agent.
- **No overlapping work.** Before starting, an agent lists the paths it will touch in its plan
  file; don't start when an open PR already changes them. 40.2% of repositories had co-active
  agent PR pairs, and replayed merges conflicted in 41.7% of different-agent pairs against 19.8%
  of same-agent pairs; about 23% of studied rejected agent PRs duplicated another open PR (study).
  A `claim-check` script that compares a plan's paths with open PRs' changed files is the cheap
  first step of the merge controller's "reject overlapping work" (not built).
- Send follow-up work in one area to the same agent or session family: same-agent pairs conflicted
  half as often (study).
- Fan out to several agents only for work that splits cleanly (independent crates, reviews),
  never for a sequential refactor: multi-agent results ranged from +81% to −70% against one agent,
  depending on whether the task decomposes (study).
- Serialize merges through the merge queue.

## Models

The routing default (plan strong, implement cheaper, explore on the cheapest) and the per-run caps
are in [agent-cost.md](agent-cost.md#model-routing-default). Re-run a small evaluation on your own
repository when models change; public leaderboards say little about your code.

## Keeping your own skills

The practice (hand-written types and interfaces, explain-the-fix, reviewing ownership, async, API
and dependency changes yourself) is in [team.md](team.md#keeping-your-skills).

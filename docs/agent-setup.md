# Agent setup

**Status:** `AGENTS.md`, `CLAUDE.md`, `.claude/settings.json` (permissions and hooks) and the
`decider-core` skill are in the template. The skills, MCP servers and parallel-agent setup below are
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

The repository fits this: `.claude/skills/` holds one in-house skill, `decider-core`, for the long,
occasional job of adding business logic in the template's shape; it is versioned with the code,
`AGENTS.md` names it, and it has no eval yet. Keep must-apply rules out of it.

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

The template's hooks format and type-check after every edit and run clippy and the tests before an
agent may stop. Permissions deny destructive git, publishing, merging and repository-setting
changes, and ask before dependencies, specs, contracts, gate config or agent config change. Hooks
only apply to Claude Code; for other agents, CI is the gate. The hooks are the part of this setup
with evidence: findings fed back in the loop measurably cut lint issues, while rule files change
agent behavior more than outcomes (see "Evidence: do gates and rules help?" in
`docs/code-quality.md`).

## Parallel agents

- One git worktree per agent; separate temporary directories, ports and data per session.
- Build cache: either one target directory per agent slot plus a shared `sccache`, or a shared
  `CARGO_TARGET_DIR` (simpler, but concurrent agents wait on Cargo's lock). Cap test threads per
  agent.
- Don't run two agents on the same crate at once; serialize merges through the merge queue.

## Models

Use the strongest model for planning, type and API design, specs and `unsafe` review; a cheaper
model can fill in function bodies under the compiler and tests. Re-run a small evaluation on your
own repository when models change; public leaderboards say little about your code.

## Keeping your own Rust skills

Hand-write the types and interfaces of new features, ask agents to explain each compiler error they
fixed, and review ownership, async, API and dependency changes yourself. Those are the judgments
the machines can't make for you.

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

Project skill (in this repository): `decider-core` scaffolds new business logic in the template's
shape.

General Rust skills worth installing for agents (`~/.agents/skills`, symlinked to `~/.claude/skills`):

| Skill | Use it when | Source |
|---|---|---|
| `rust-pragmatic-guidelines` | A rule by ID (M-…), the lint table, agent pitfalls | [microsoft/rust-guidelines](https://github.com/microsoft/rust-guidelines) |
| `rust-best-practices` | Writing or refactoring everyday Rust | [apollographql/skills](https://github.com/apollographql/skills) |
| `rust-skills` | One rule out of 265, by prefix | [leonardomso/rust-skills](https://github.com/leonardomso/rust-skills) |
| `rust-project-bootstrap`, `rust-code-review`, `rust-testing`, `rust-toolchain-ci` | Skeletons, diff review, tests, CI | [gripebomb/pi-rust-skills](https://github.com/gripebomb/pi-rust-skills) |

Treat third-party skills as code that runs with your permissions: read them before installing,
record the upstream commit, and update by diffing.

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

# Refinements from the Vela adoption (December 2026)

**Status:** done: the record of the changes made on branch `refine/vela-adoption`, from template
commit 082ef48.

On December 10 and 11, 2026, Vela (a 486,000-line Rust workspace, an event-sourced task ledger on
SQLite) adopted this template: the xtask gate, ratchets for old debt, EARS specs, a pure `no_std`
core, Kani, skills and hooks. About 40 work lanes ran, mostly built by cheap models and reviewed by
strong ones. This page lists what that run changed in the template, the lesson each change comes
from, and what stays as it is. The evidence is Vela's adoption plan (decisions D1 to D11), its
scorecard, the lane briefs and the fixes Vela made to its copy of `xtask/`.

## Changes

| # | Change | Lesson |
|---|---|---|
| 1 | Kani is for small pure rules that prove in seconds. `cargo xtask kani` runs the proofs with CI's flags in its own process group under a time budget, kills the whole group when the budget runs out (cbmc included), and fails when a `kani::cover!` is unsatisfiable or unreachable. A harness too slow for the budget is parked with `#[cfg_attr(kani_slow, kani::proof)]`, still compiles, and is no evidence: `spec-evidence` rejects a citation of a parked harness. The `kani-slow` feature, `slow` module and main-only `kani-slow` CI job go. `skill-eval` fails a harness with no `kani::any`. The harness pitfalls go in `deeper-verification.md` and the `decider-core` skill. | About 20 Vela harnesses never finished in 6 minutes; one worker day on proofs found no bug; workers wrote fixed-example harnesses, unbounded string compares and covers their own assumptions made unreachable; a `perl alarm` around `cargo kani` left cbmc running (D9, D11) |
| 2 | `large-scale-change.md` says how to ratchet old debt: count per area, not per file, and measure growth against the current counter run over the accepted tree, never against the stored count. No ratchet code ships: the template has no debt to ratchet. | Vela's git-anchored ratchet read a better counter as growth, and per-file counts read moved code as new debt (Vela commits `3da8927f`, `573995c1`) |
| 3 | `.claude/settings.json` has no `ask` list: owner zones are guarded by CODEOWNERS review and the docs, no-go zones stay denied. A person who wants prompts in an attended session adds them to their own `settings.local.json`. A test keeps the `ask` list out. | `ask` entries prompt even under `--dangerously-skip-permissions`, so an unattended session stopped for approval |
| 4 | `large-scale-change.md` gets the frozen-oracle recipe and the no-behaviour-change checklist; a `move-rule` skill carries it. | Moving rules with no behaviour change worked when the old function was frozen in a test and compared with the new one by properties and replay; it failed when a lane skipped it, tested a frozen copy against a hand-written table, or froze dead fields |
| 5 | Review guidance: one focused investigation per changed behaviour, a P0 to P3 bar, a JSON verdict, at most three rounds. A `review-bar` skill and a `review` subagent carry it. | One LLM pass over a large diff never found a real defect and returned wrong FAILs; focused reviews from another model family found every real drift |
| 6 | Plans and the `write-plan` skill: files owned, one owner per rule, a claims table with exit codes, BLOCKED instead of guessing, never weaken a check. A `build-lane` skill carries the builder's loop. `plan-tier` requires the Completion report section in cheap plans. | What made cheap builders succeed; two parallel lanes each made "the one copy" of the same rule |
| 7 | Skills live in `.agents/skills/` (the cross-vendor path); `.claude/skills` is a symlink to it because Claude Code reads only `.claude/skills/`. `skill-eval` checks every skill's frontmatter, length and eval cases, not only `decider-core`'s. | Vela added a check for `.agents/skills/`; the template graded one skill of five |
| 8 | `cargo xtask ci` and `fast` name every missing gate tool before running anything. `test-quality.md` adds the frozen-clock pitfall and "one heavy build per machine". | Gate tests timed out under load next to other builds; the causes were a frozen test clock against real-time polling and a self-test racing its own build |
| 9 | `template-sync.md` adds "Adopting the template in an existing repository": a greenfield-strict and a brownfield-ratchet profile, and what Copier can and cannot do there (record the adopted template commit instead). | Vela did not adopt the strictest lints (D9) and never used Copier sync |
| 10 | Exact-path exemptions for deliberate hidden-character test data; file splits repoint every reference; one file per arm for registries parallel lanes extend; synthetic fixture names. | Small items from the lanes |

## Not changed, and why

- **The ratchet code itself.** Vela's ratchets are about 1,500 lines tied to its debt (rusqlite in
  command files, `#[allow]` counts). A generated project starts with no debt, so shipping them adds
  untested machinery. The design is documented instead (change 2).
- **An owner-zone approval gate.** On GitHub, CODEOWNERS with branch protection already blocks a
  change to an owner zone without the owner's review; a second, local check with approval markers
  would add friction for the owner too. Without branch protection, `repository-setup.md` already
  says what to do.
- **Vela's `repo-rules` and `dev-flow-release` skills.** Must-apply rules belong in `AGENTS.md`
  ([agent-setup.md](agent-setup.md#skills)), and the release flow is Vela's own.
- **The 70-line function, bool-parameter and missing-docs lints.** They stay the default for a new
  project, where they cost nothing; the brownfield profile says how to defer them (change 9).
- **The Lean model and Aeneas.** Already opt-in; Vela did not use them.
- **A `verify` command.** Vela ran its CI jobs locally (`cargo xtask verify`) because it has no CI
  (D1). The template keeps GitHub jobs; `cargo xtask kani` is the local half that matters.
- **The `after-edit` hook.** It checks the whole workspace after every edit, which Vela narrowed to
  the touched crate on 486,000 lines; at the template's size the whole workspace is fast.

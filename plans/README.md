# plans/

One file per non-trivial change: `plans/<issue-number>-<slug>.md`, committed in the PR that
implements it and named on the PR template's `Plan:` line. The triage table in `AGENTS.md` says
when a plan is required; a change to one function needs none, because a heavy or wrong plan does
worse than none (study, [agent-setup.md](../docs/agent-setup.md#planning-non-trivial-work)).
Every plan starts with a `Tier:` line ([below](#tier)).

## Sections

1. **Goal and issue:** one paragraph and the issue link.
2. **Relation:** equivalence, same contract, bug fix or new behavior.
3. **Files and APIs touched:** real paths in this repository. `cargo xtask tidy` fails on a
   backticked path that doesn't exist. A plan lists the files its own work creates or deletes,
   one backticked path per bullet, in `## Creates` and `## Deletes` sections; the check skips
   those paths in that plan only. Every other path in a plan, and every other page, stays strict.
4. **Steps.**
5. **Progress:** what is done; update it before a handoff or a context compaction.
6. **Surprises and discoveries.**
7. **Decision log:** an entry that changes structure, a dependency, an interface or a gate becomes
   an ADR ([docs/adr/0000-template.md](../docs/adr/0000-template.md)).
8. **Outcome:** what shipped, and the diff checked against the steps.

The sections follow OpenAI's ExecPlan shape (guideline). A plan is a working file, not a spec: the
approved meaning lives in `specs/`.

## Owner approval

When the owner approves a change to the owner-approved zones (`AGENTS.md`) for a whole plan,
record it in the plan under `## Owner approval`: the owner's own words, the date and the paths the
words cover. Later steps of that plan need no new approval; anything outside those words does
([landing.md](../docs/landing.md#owner-approval)).

## Tier

Every plan starts with:

```text
Tier: frontier | mid | cheap
Tier reason: <one line: why this tier can do it>
```

The spec in `specs/` is the same for every tier; the tier only decides how much of the "how"
this plan fixes in advance.

- **frontier**: goal, spec ids, files or area, the gate command. No step list unless asked.
  Don't add emphasis words, "be thorough" lines, or rules the spec already states: current
  frontier models follow them too literally (official).
- **mid**: the above plus an ordered step outline and the named tests.
- **cheap**: the above plus, per step: allowed files, new or changed signatures, the test
  written first, the "Done when" command with expected output, and exact code for fragile
  logic; a Facts section (verified call shapes and paths); a Forbidden list; Stop conditions.
  Each step is at most about 150 diff lines. If the plan does not meet this, the task is not
  a cheap-tier task.

**Re-tier instead of stretching.** When a cheap plan's steps exceed about 150 diff lines, or the
plan only works by carrying whole files' contents, write `Tier: mid` (or `frontier`) with that
reason on the `Tier reason:` line, even when cheap was asked for. New behavior is frontier work
([agent-cost.md](../docs/agent-cost.md#model-routing-default)), and so is replacing the example
domain in a new project ([repository-setup.md](../docs/repository-setup.md#starting-a-new-project)):
in a test drive that plan was 20 steps and about 6,700 lines, because the planner wrote every
file first. Split such work into a frontier or mid plan for the new code and cheap plans for the
follow-ups that fit.

A `Tier: cheap` plan starts from [_template-cheap.md](_template-cheap.md). `cargo xtask plan-tier`
(a gate) fails one without Facts, Allowed files, Forbidden, Stop conditions or Completion report,
or with a step that has no Test first line or no Done when line that runs `cargo clippy`, `cargo check` or
`cargo xtask ci` (`xtask/src/plan_tier.rs`). Which tier does which work:
[agent-cost.md](../docs/agent-cost.md#model-routing-default).

## Plans that run in parallel

What made cheap builders succeed across about 40 parallel lanes in the Vela adoption (December
2026, [large-scale-change.md](../docs/large-scale-change.md#parallel-lanes)): a two-sentence goal,
the non-goals, the files each plan owns (no two live plans share one), each rule owned by exactly
one plan, a verification loop on the real tree, a report that is DONE or BLOCKED with a claims
table of commands and exit codes, and "never weaken a check". The builder loads the `build-lane`
skill.

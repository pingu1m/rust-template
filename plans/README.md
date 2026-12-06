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
   backticked path that doesn't exist.
4. **Steps.**
5. **Progress:** what is done; update it before a handoff or a context compaction.
6. **Surprises and discoveries.**
7. **Decision log:** an entry that changes structure, a dependency, an interface or a gate becomes
   an ADR ([docs/adr/0000-template.md](../docs/adr/0000-template.md)).
8. **Outcome:** what shipped, and the diff checked against the steps.

The sections follow OpenAI's ExecPlan shape (guideline). A plan is a working file, not a spec: the
approved meaning lives in `specs/`.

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

A `Tier: cheap` plan starts from [_template-cheap.md](_template-cheap.md). `cargo xtask plan-tier`
(a gate) fails one without Allowed files, Stop conditions, or a Done when line in each step
(`xtask/src/plan_tier.rs`). Which tier does which work:
[agent-cost.md](../docs/agent-cost.md#model-routing-default).

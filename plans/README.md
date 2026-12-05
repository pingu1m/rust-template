# plans/

One file per non-trivial change: `plans/<issue-number>-<slug>.md`, committed in the PR that
implements it and named on the PR template's `Plan:` line. The triage table in `AGENTS.md` says
when a plan is required; a change to one function needs none, because a heavy or wrong plan does
worse than none (study, [agent-setup.md](../docs/agent-setup.md#planning-non-trivial-work)).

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

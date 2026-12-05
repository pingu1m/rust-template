# Team: roles, ownership and skills

**Status:** documented only. CODEOWNERS names one owner for every human-owned path; the roles,
capacity rule and practices below are what to adopt as people join. The PR template's
`Launched by:` and `Human reviewer:` lines are in place.

## Five roles

| Role | Owns | Approves |
|---|---|---|
| **Spec owner** | Behavior: `specs/`, `contracts/`, `docs/adr/` | New-behavior PRs and ADRs |
| **Verification owner** | The checks: `xtask/`, `verification/`, `fuzz/`, `crates/domain/src/proofs.rs`, `clippy.toml`, `.cargo/mutants.toml`, the skill eval | Changes to what the gate checks |
| **Policy owner** | Merge and agent policy: `.github/`, `.claude/`, `AGENTS.md`, `CLAUDE.md`, the other agent config, `renovate.json`, lane rules | Changes to who or what may merge |
| **Auditor** | The random audit sample of lanes A–C | Audit findings; never audits a PR they launched |
| **Agent operator** | The PRs they launch | Nothing they launched: the reviewer is someone else |

Small teams already run high agent volume this way: OpenAI's 3 to 7 engineers merged about 1,500
PRs in five months, with human QA capacity as the bottleneck; Stripe merges over 1,300 agent PRs a
week, each reviewed by an engineer other than the one who launched it (study, self-reported). No
source gives a staffing ratio for 1,000 PRs a day.

**Solo project:** one person may hold every role, but say so in this page, and the auditor is
still never the operator of the PR being audited (a second person, or no audit of your own PRs).

## Ownership (RACI per human-owned path)

R = responsible, A = accountable, C = consulted, I = informed.

| Path | Spec owner | Verification owner | Policy owner | Agent operator |
|---|---|---|---|---|
| `specs/`, `contracts/` | A, R | C | I | R (drafts, with approval) |
| `docs/adr/` | A | C | C | R (drafts "proposed") |
| `xtask/`, `clippy.toml`, `verification/`, `fuzz/` | C | A, R | I | R (with approval) |
| `.github/`, `.claude/`, `AGENTS.md`, agent config, `renovate.json` | I | C | A, R | I |
| `Cargo.toml` files, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, `.cargo/config.toml` | I | C | A, R | R (proposes) |

**CODEOWNERS with teams:** replace the single owner with teams per role (spec, verification and
policy owners), each a visible team with write access (official: a team owner without write access
doesn't count), at least two people per human-owned path. With code-owner review required, any one
listed owner approves, and the last matching pattern wins, so order rules most general first.
Microsoft found that many low-expertise contributors to a component went with more post-release
failures (study), which argues for few, named owners backed by a team.

## Review capacity

- Lane-D PRs and audit samples get a first response within **24 working hours** (guideline:
  Google's expectation).
- A reviewer's queue is capped at what they read in **at most 60 minutes a day, at most 400 lines
  per sitting** (vendor ⚠: SmartBear; only the 200–400-line figure comes from the Cisco study).
  Starting values.
- When lane-D plus audit volume exceeds that, the controller **holds lane-D PRs; it never lowers
  the bar**.
- Track first-response time and lane-D queue age weekly ([delivery-metrics.md](delivery-metrics.md)).

## On-call

Not needed until the template is a deployed service ([operations.md](operations.md)). Then:

- The rotation comes from spec and verification owners, not from agent operators alone.
- At least 8 people on one site or 6 per site on two; otherwise declare **business hours only, no
  pager**. At most 25% of anyone's time on call, at most two incidents per 12-hour shift
  (guideline: Google SRE book).
- Everyone on call at least once a quarter, so they stay in touch with production (guideline).
- A quarterly **Wheel of Misfortune** drill: replay a past incident from the event log through the
  core and walk the runbook.
- Ops and incident agents propose; people decide.

## Keeping your skills

Skill loss is measured and depends on how you use the agent. In a 52-developer trial, the AI group
scored 50% against 67% on a later quiz, worst on debugging; those who asked for explanations kept
65% or more, those who delegated fell below 40% (study; 2–7 people per pattern, not causal). Experts
show automation complacency too, and training or instructions don't prevent automation bias
(study); the fix aviation prescribes is regular hands-on practice (official: FAA SAFO 13002).

- **Hand-written core work:** people write the types and the spec changes for new domains, and each
  person makes at least one decider change a month without an agent, reviewed normally.
- **Explain the fix:** every lane-D PR carries a "Why this is correct" paragraph a person wrote
  (the PR template asks); the agent may answer questions, never draft it.
- **The agent as tutor when learning:** ask conceptual questions and for explanations, not for the
  code. A hint-only tutor removed the exam harm in a 1,000-student field trial (study).
- **Drills:** the quarterly incident drill above, plus a quarterly "debug without an agent" session
  on a mutant from the mutation report: debugging is what fades first.
- **Calibration:** auditors note whether they would have approved before reading the evidence, to
  catch over-trust.
- Track each person's share of hand-written PR lines per quarter as a health signal, never a
  target.
- **In Rust specifically:** hand-write the types and interfaces of new features, ask the agent to
  explain each compiler error it fixed, and review ownership, async, API and dependency changes
  yourself. Those are the judgments the machines can't make for you.

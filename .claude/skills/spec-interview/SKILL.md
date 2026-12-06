---
name: spec-interview
description: Interview the issue author in rounds of at most five questions, each with a recommended answer, until the expected behavior is settled, then open a Status draft spec PR from specs/_template.md with the answers as EARS rows. Use when a new-behavior issue lacks expected behavior, area or acceptance criteria, or when asked to turn an issue into a spec.
---

# spec-interview

<!-- Adapted from mattpocock/skills `skills/productivity/grilling/SKILL.md` at commit
     f72828b1963140a33111a18bb3c4c64ebac305bc (MIT, see LICENSE in this folder). Changes: a cap of
     five questions per round, posted on the issue with the `needs-clarification` label; the end
     product is a draft spec PR; plain-text question markers. -->

## When to use

A **new behavior** issue arrives and its expected behavior, area or acceptance criteria are
missing, vague or contradict `specs/` (the triage in `docs/spec-governance.md`). Use this instead
of guessing: the answers become the spec's requirement rows. Skip it for equivalence, same-contract
and bug-fix work, and for an issue whose EARS lines already answer every question.

## The interview

Interview the issue author until you reach a shared understanding. Map this as a **design tree**:
every decision branches into the decisions that hang off it.

Work the tree in **rounds**. The **frontier** is every decision whose prerequisites are already
settled: the questions you can ask _now_ without guessing at answers you haven't heard yet. Ask
**at most five** frontier questions per round, as one comment on the issue, number each question
and give your recommended answer. Add the `needs-clarification` label and stop until the author
answers. If the frontier holds more than five, ask the five whose answers unblock the most others.

Format a round like so:

```text
**Q1 - <question title>**: <question body, might be multiple paragraphs, including multiple choices>

Recommended: <your recommended answer>

---

**Q2 - <question title>**: <question body>

Recommended: <your recommended answer>
```

Word each question so "yes" accepts your recommended answer. For a question with options, letter
them (A, B, C) and recommend one, so "yes" takes the recommendation and a letter picks another.
Number questions on across rounds (round 2 starts at Q6), so an answer like "Q7: B" is never
ambiguous.

Each round the author answers reshapes the tree: settled decisions push the frontier outward and
unblock questions that depended on them. Recompute the frontier and ask the next round. A question
whose answer depends on another question still open in this round belongs to a _later_ round, not
this one.

Finding _facts_ is your job, never the author's. When a frontier question needs a fact from the
repository (a spec row, an error code, a test, a file), look it up yourself, or dispatch a
subagent with a fresh context to find it; don't ask the author for anything you could look up.
The _decisions_ are the human's: put each to them and wait.

The interview is done when the frontier is empty: every branch of the design tree visited,
nothing left silently assumed. Do not act on it until the author confirms you have reached a
shared understanding.

## The end product: a draft spec PR

1. Remove the `needs-clarification` label.
2. Copy `specs/_template.md` to `specs/<domain>.md` (or edit the existing domain's spec) with
   `Status: draft`. Write each settled behavior as one EARS row in Requirements, with the test
   name or scenario that will check it in the Evidence column; every rejectable command gets an
   `IF … THEN` row. When one command can break several rules, add a row that says which code
   wins (`WHEN a command breaks more than one rule THE SYSTEM SHALL reject it with the first code
   in its Rejected with cell`). Say in Interfaces or Terms what each event carries, since replay
   can re-check only what the events hold. Record a decision the author left to you as an
   assumption marked **guess**; leave at most three `[NEEDS CLARIFICATION: …]` markers for the
   owner.
3. Write each scenario a row cites in `contracts/<domain>/` in the same PR: `<name>.scenario` for
   a new draft spec, `<name>.scenario.pending` for a change to an approved one
   (`docs/spec-governance.md`, Changing an approved spec). Name paths that come later, such as
   the event corpus folder, without backticks: tidy fails a backticked path that doesn't exist.
4. Run `cargo xtask spec-ears` and `cargo xtask spec-evidence`;
   the draft's missing tests are listed as pending.
5. Open a spec-only PR (`specs/` and `contracts/`), linking the issue, for the owner's review.

# ADR 0002: The Lean model and Aeneas are opt-in in generated projects; Kani stays on

- **Status:** accepted
- **Date:** 2026-12-05
- **Deciders:** @pingu1m (owner)
- **Enforced by:** the `formal_model` question in `copier.yml` (default false) and its conditional
  `_exclude` entries; `cargo xtask tidy` (`xtask/src/template_copies.rs`) checks every twin
  renders back to its file and that the excluded paths match `FORMAL_MODEL_PATHS`; the
  `generated-project` workflow runs a project's gate for both answers

## Context

The template ships every verification layer as a running example: Kani harnesses on the core, a
Lean reference model with kernel-checked theorems, witnesses, spec mutants, a compiled Lean oracle
with a differential and a scenario test, and Aeneas proofs about the translated Rust. Every project
generated from it got all of them. What each layer found in our own runs (self-reported, one
template family, a handful of test drives):

- **Kani** caught one real bug cheaply: refusing a withdrawal of the whole balance, which every
  property test missed because random amounts almost never equal the balance.
- **The Lean model** caught no code bug. Its value was showing that our theorems were weaker than
  the spec: 10 of 16 spec mutants survived until the spec-table theorem `decide_matches_the_spec`
  was added.
- **The one real spec bug** (two concurrent clients losing a command under version 1 of the ledger)
  came from the deterministic simulation, not from any proof.
- **Cost:** every test drive on a new domain paid to rewrite the Lean model, its theorems and its
  spec mutants; the Rust drive also had to drop Aeneas.

AWS Cedar reports the same ratio: its Lean proofs found 4 bugs, its differential and property
tests 21 (study, FSE 2024, arXiv 2407.01688; self-reported). The article behind our proof rules
says proof pays where the spec is objective, slow to change and costly to get wrong (secondary,
opinion; [sources.md](../sources.md#proofs-and-specifications)).

## Decision

1. Copier asks `formal_model` (bool, default **false**). With false, a project gets no
   `verification/lean-model/`, `verification/aeneas/`, `verification/spec-mutants.sh`,
   `verification/check-axioms.sh`, `crates/domain/tests/it/lean_oracle.rs`, `lean` job,
   `aeneas.yml` workflow or Lean row in its spec. Aeneas follows the same answer, to keep one
   question.
2. **Kani stays on in every project**, `decide_matches_the_spec` (the code against the spec table)
   included: it is cheap, in the language, and found a real bug.
3. Everything else learned about proving the right thing stays on in every project: spec-table
   equivalence in Kani, mutation testing, the simulation, `verification/TRUSTED-BASE.md` (trimmed
   to what the project has), human ownership of reference rules, and the reward-hacking rule.
4. This repository keeps every layer and runs all of them in CI: it is the worked example a
   project copies from when it turns the model on later
   ([deeper-verification.md](../deeper-verification.md#the-formal-model-is-opt-in)).

## Alternatives considered

- **Keep everything on by default.** Every new domain pays the Lean rewrite before its first
  feature, for a layer that found no code bug here.
- **Drop the Lean model from the template.** Loses the worked example for domains where proof does
  pay (money, parsers, crypto), and the spec-mutant lesson with it.
- **Make Kani opt-in too.** Kani found the only code bug a proof found, runs in seconds and needs
  no second language.

## Consequences

- A new project's gate and CI are smaller, and the rename and replace steps have fewer files.
- A project that later needs the model re-runs `copier update` with `formal_model=true` (or copies
  the folders from the template), then models its own rules; nothing in its other layers changes.
- Files whose content depends on the answer are Copier twins (`*.jinja` beside the plain file):
  `AGENTS.md`, `specs/ledger.md`, `verification/TRUSTED-BASE.md`, `ci.yml`, `verify-main.yml` and
  the domain's test `main.rs`. Each is checked to render back to its plain file with this
  repository's answers, so the two can't drift silently; editing one means editing both.
- The evidence for the decision is small and our own; revisit it if a project's Lean model starts
  catching code bugs the other layers miss.

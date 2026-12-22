# Onboarding

**Status:** for people joining a project built from this template. Agents start from
[`AGENTS.md`](../AGENTS.md) instead.

Your job here is mostly to approve **meaning** (specs and contracts) and to read **evidence**, not to
read every diff. This page gets you to the point where you can do both.

## 1. Install the tools

```bash
rustup toolchain install          # the pinned toolchain from rust-toolchain.toml
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli cargo-shear@1.14.1
cargo install --locked prek@0.6.0                           # git hooks; also gitleaks 8.30.1, as CI
cargo install --locked cargo-mutants                        # optional; CI runs it after merges
cargo install --locked kani-verifier && cargo kani setup    # optional; CI runs it after merges
```

Then install the git hooks once per clone: `cargo xtask hooks` (it runs `prek install`). People
install them; agents never install, skip or edit hooks, and never use `--no-verify`. Pre-commit
checks the staged change in under 2 s (secrets, merge markers, large files, private keys, format,
typos); pre-push runs `cargo xtask fast`. They are fast feedback; the required CI checks are the
gate ([ci-budget.md](ci-budget.md)).

Kani downloads its own toolchain, so most people never run it locally: the `kani` CI job checks
every harness, including the ones a PR adds, and the spec rows that cite them are verified there,
not before you push. How to read its log:
[repository-setup.md](repository-setup.md#starting-a-new-project) ("Kani locally").

The Lean model and Aeneas, in a project generated with `formal_model` true, need `elan`; you only
need them to change a proof ([deeper-verification.md](deeper-verification.md)).

## 2. Run the gate

```bash
cargo xtask ci          # every gate CI runs, stops at the first failure (seconds on a warm cache)
cargo xtask ci --keep-going   # every gate, naming every failure in one run
cargo run -p cli        # try the example: type `1 open`, `2 deposit 100`, ...
```

A green `cargo xtask ci` is what "done" means locally. CI adds a fuzz run, compiles the Kani
harnesses and, with the formal model, runs the Lean differential test; those jobs (`gate`,
`kani`, `fuzz`, `mutants`, and `lean` with the formal model) are the required checks. The proofs
and mutation testing run after the merge ([landing.md](landing.md#the-slow-lane)). On a private repository on a free GitHub plan nothing makes
them required: GitHub refuses rulesets there, so a red PR can merge and only CI's report and
`verify-main` (which keeps `verified` at the last green commit) tell you
([repository-setup.md](repository-setup.md)).

## 3. Learn the shape

Read, in this order: [`README.md`](../README.md), [`ARCHITECTURE.md`](../ARCHITECTURE.md) (the
codemap), the spec in [`specs/`](../specs/) (what an approved spec looks like), then
[functional-patterns.md](functional-patterns.md) and [verification-stack.md](verification-stack.md).
The rest of the manual is listed in [README.md](README.md), with the lifecycle map that says which
stages of a product's life these pages cover and which they don't yet.

## 4. Approve a spec change

A PR that declares **new behavior** changes `specs/` and `contracts/`; CODEOWNERS routes it to you.
It is a separate spec PR, merged before any code: the spec's `**Status:** draft` makes the gate
report the tests it names that don't exist yet as pending instead of failing, and the
implementation PR sets `approved`, which makes them required
([spec-governance.md](spec-governance.md#the-spec-package)). Review it in this order:

1. **The relation.** The PR template asks for one of equivalence, same contract, bug fix or new
   behavior. A PR that changes `specs/` or `contracts/` and declares anything but new behavior is
   wrong; send it back.
2. **The spec diff.** Read the contract table and invariants as the product owner: is this the
   behavior you want, including the rejections and their error codes? Error codes are added, never
   renamed or reused.
3. **The evidence column.** Every new invariant names a test, Kani harness or contract that checks
   it. `cargo xtask spec-evidence` already proved the names exist (or, in a draft, listed them as
   pending in the gate log); you judge whether that kind of evidence is strong enough (a proof
   for a per-command law, a property for a sequence law).
4. **The scenarios.** New lines in `contracts/<domain>/*.scenario` show the behavior on concrete
   examples, including at least one rejection per new error code.
5. **Nothing weakened.** No property, harness, scenario or spec row was deleted or loosened to make
   the change pass. Bump the spec's `Version` line with a one-line reason.

Approve only the meaning; the code itself is checked by the gates. See
[spec-governance.md](spec-governance.md) for why the spec is the weak point.

## 5. Read the evidence

Every CI run uploads two files as artifacts (and, on public repositories, signs them):

- `evidence.json` from the `gate` job: `change.commit` and `change.tree` (the exact code checked;
  `dirty: true` means uncommitted changes and should never appear in CI), `environment` (toolchain
  and lockfile id), `policy` (git ids of the specs, contracts, gate code and configuration, agent
  settings, CI and supply-chain files: if one differs from `main`, the PR changed a rule, not just
  code), `gates` (each gate's result and seconds) and `result`.
- `bundle.json` from the `evidence-bundle` job: the commit, the result of every required job, the
  gate evidence embedded whole, and an overall `result` that is `passed` only when every listed
  job succeeded.

To check a signature: `gh attestation verify bundle.json --repo <owner>/<repo>`. Details:
[verification-stack.md](verification-stack.md#the-evidence-file).

## 6. Where things are

| Question | Page |
|---|---|
| Which stages of the lifecycle are covered, and which are not | [README.md](README.md#lifecycle-map) |
| How a PR merges on evidence, and who reviews what | [trusted-merge.md](trusted-merge.md) |
| GitHub settings and starting a new project | [repository-setup.md](repository-setup.md) |
| What makes a test strong | [test-quality.md](test-quality.md), [code-quality.md](code-quality.md) |
| How agents are set up, and the skill eval | [agent-setup.md](agent-setup.md) |
| Who owns which path, review capacity, on-call, and the judgments to keep doing yourself | [team.md](team.md) |

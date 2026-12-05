# Onboarding

**Status:** for people joining a project built from this template. Agents start from
[`AGENTS.md`](../AGENTS.md) instead.

Your job here is mostly to approve **meaning** (specs and contracts) and to read **evidence**, not to
read every diff. This page gets you to the point where you can do both.

## 1. Install the tools

```bash
rustup toolchain install          # the pinned toolchain from rust-toolchain.toml
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli
cargo install --locked cargo-mutants                        # optional; CI runs it on PRs
cargo install --locked kani-verifier && cargo kani setup    # optional; CI runs it
```

The Lean model and Aeneas need `elan`; you only need them to change a proof
([deeper-verification.md](deeper-verification.md)).

## 2. Run the gate

```bash
cargo xtask ci          # every gate CI runs, stops at the first failure (seconds on a warm cache)
cargo run -p cli        # try the example: type `1 open`, `2 deposit 100`, ...
```

A green `cargo xtask ci` is what "done" means locally. CI adds Kani, the Lean differential test, a
fuzz run and diff-scoped mutation testing; those five jobs (`gate`, `kani`, `lean`, `fuzz`,
`mutants`) are the required checks.

## 3. Learn the shape

Read, in this order: [`README.md`](../README.md), [`ARCHITECTURE.md`](../ARCHITECTURE.md) (the
codemap), [`specs/ledger.md`](../specs/ledger.md) (what an approved spec looks like), then
[functional-patterns.md](functional-patterns.md) and [verification-stack.md](verification-stack.md).
The rest of the manual is listed in [README.md](README.md), with the lifecycle map that says which
stages of a product's life these pages cover and which they don't yet.

## 4. Approve a spec change

A PR that declares **new behavior** changes `specs/` and `contracts/`; CODEOWNERS routes it to you.
Review it in this order:

1. **The relation.** The PR template asks for one of equivalence, same contract, bug fix or new
   behavior. A PR that changes `specs/` or `contracts/` and declares anything but new behavior is
   wrong; send it back.
2. **The spec diff.** Read the contract table and invariants as the product owner: is this the
   behavior you want, including the rejections and their error codes? Error codes are added, never
   renamed or reused.
3. **The evidence column.** Every new invariant names a test, Kani harness or contract that checks
   it. `cargo xtask spec-evidence` already proved the names exist; you judge whether that kind of
   evidence is strong enough (a proof for a per-command law, a property for a sequence law).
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

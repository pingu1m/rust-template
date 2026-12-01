# rust-template

A starting point for Rust projects where most code is written by AI agents and most changes should
merge on machine-checked evidence instead of a human reading the diff.

It is a small, working workspace (an example ledger) that already has the whole setup:

- **A pure functional core** (`crates/domain`): `decide` and `evolve`, no I/O, total functions,
  wrong states unrepresentable, stable error codes.
- **A thin imperative shell** (`crates/app`) that owns every effect behind traits, and a thin binary
  (`crates/cli`).
- **Human-owned intent:** an approved spec package (`specs/ledger.md`) and executable acceptance
  scenarios (`contracts/`) that agents read but cannot change.
- **Evidence at several strengths:** property tests (proptest), contract scenarios, Kani proofs with
  `kani::cover!` against vacuous proofs, diff-scoped mutation testing.
- **One gate:** `cargo xtask ci` runs fmt, clippy (`-D warnings`, pedantic + agent guardrails),
  nextest, doctests, rustdoc, cargo-deny, cargo-machete, typos, layer rules and tidy rules.
- **An evidence file:** `cargo xtask evidence` writes `target/evidence/evidence.json`, binding gate
  results to the commit, toolchain, lockfile and policy files; CI signs it with an artifact
  attestation.
- **Agent setup:** `AGENTS.md` (short index), `CLAUDE.md` (imports it), `.claude/settings.json`
  (permissions plus hooks: check after every edit, clippy and tests before stopping, no edits to
  contracts or specs).
- **Supply chain:** crates.io only, licence allow-list, advisories, a 3-day publish-age cooldown ready to enable (commented in `.cargo/config.toml` until the pinned Cargo supports it),
  `--locked` everywhere.

## Use it for a new project

1. On GitHub, **Use this template → Create a new repository**, then clone it.
2. Set `repository` in `Cargo.toml` and the owner in `.github/CODEOWNERS` and `specs/`.
3. Replace the ledger with your domain, keeping the shape: pure `decide`/`evolve` in `domain`,
   effects in `app`, a spec in `specs/`, scenarios in `contracts/`, properties and Kani harnesses for
   each invariant.
4. Rename crates if you like (folder name = crate name), then update `xtask/layers.toml` and the
   codemap in `ARCHITECTURE.md`.
5. In the repository settings, require the `gate` check (and `kani`) on `main`, enable the merge
   queue, and require code-owner review.

## Tools

```bash
rustup toolchain install          # the pinned toolchain from rust-toolchain.toml
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli
cargo install --locked cargo-mutants              # optional locally; CI runs it on PRs
cargo install --locked kani-verifier && cargo kani setup   # optional locally; CI runs it
```

## Commands

```bash
cargo xtask ci          # every gate; stop at the first failure
cargo xtask evidence    # every gate; write target/evidence/evidence.json
cargo xtask layers      # dependency direction and core purity
cargo xtask tidy        # file size, lint-exception reasons, to-do markers
cargo kani -p domain    # prove the core's obligations
cargo run -p cli        # try the example: type `1 open`, `2 deposit 100`, ...
```

## Why it is built this way

Agents can now produce far more changes than people can review. The answer is not more reviewers
but changing what needs review: humans approve **meaning** (a small set of stable specs and
contracts), and machines check **conformance** on every change (types, properties, contracts,
proofs, mutation scores), with the result recorded as evidence. A change that keeps the approved
contracts can merge on that evidence; a change to the contracts goes to a human.

See [`docs/functional-patterns.md`](docs/functional-patterns.md) for the eight functional
programming techniques the template uses and what each one catches, and
`docs/adr/0001-functional-core.md` for the decision record.

## Not included yet

- Verus or Aeneas → Lean proofs for deeper functional correctness (the core is shaped to allow them).
- A merge controller that checks the evidence file and applies risk lanes before auto-merging.
- Deterministic simulation for concurrent or distributed shells.

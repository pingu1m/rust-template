# AGENTS.md

A Rust workspace built so that agent-written changes arrive with machine-checked evidence. The
example domain is a small ledger; the shape (pure core, thin shell, human-owned contracts) is the
point. Read [ARCHITECTURE.md](ARCHITECTURE.md) for the codemap and
[docs/README.md](docs/README.md) for the engineering manual (how changes are verified and merged).

## The gate

```bash
cargo xtask ci          # every gate CI runs; must pass before you say "done"
cargo xtask evidence    # the same gates, plus target/evidence/evidence.json
cargo xtask --help      # the single checks: layers, tidy
```

Run the full gate once per feature or milestone, not after every edit.

## While iterating on one crate

```bash
cargo check -p <crate>
cargo nextest run -p <crate>
cargo clippy -p <crate> --all-targets -- -D warnings
```

Use `rustc --explain <code>` for an unfamiliar error.

## After X, run Y

| After you… | Run |
|---|---|
| change `crates/domain` | `cargo nextest run -p domain` (properties + contracts); Kani, the Lean differential test and Aeneas run in CI (local commands: `docs/deeper-verification.md`) |
| change a ledger rule | it's a spec change: update `specs/`, `contracts/`, the Lean model in `verification/lean-model/` and, if installed, rerun `verification/aeneas/extract.sh` (all owner-approved) |
| change `crates/cli`'s parser | `cd fuzz && cargo +nightly fuzz run parse_command -- -max_total_time=60` |
| add a crate | add it to `xtask/layers.toml` and the codemap in `ARCHITECTURE.md`; then `cargo xtask layers` |
| need a new dependency | **stop and ask**: propose the crate, its docs.rs link and why std or existing deps don't do |
| change public docs | `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS="-D warnings"` |

## Declare the relation of every change

Every PR says which one it is (the PR template asks):

- **equivalence**: a refactor; behavior must not change.
- **same contract**: new implementation, same spec; properties, contracts and proofs must still pass.
- **bug fix**: unchanged outside the defect; add a failing test first.
- **new behavior**: needs a spec change in `specs/` and a contract change in `contracts/`, which only a human approves.

## Rules the gate enforces

- Lints: the workspace block in `Cargo.toml`; every warning is an error in CI. An exception is
  `#[expect(lint, reason = "…")]`, never a bare `#[allow]`.
- Layers: a crate depends only on its own layer or lower (`xtask/layers.toml`). `domain` reaches no
  runtime, clock, randomness, network or storage crate.
- Purity: `domain` is `no_std` (no files, network, clocks, env or threads), and denies raw integer
  arithmetic and slice indexing. Use checked operations and the newtypes.
- Spec evidence: every invariant row in `specs/*.md` names a test, Kani harness or contract that
  exists (`cargo xtask spec-evidence`).
- Tidy: files at most 800 lines before tests, every lint exception has a reason, every to-do names an issue.
- Supply chain: `cargo deny` (licences, advisories, sources: crates.io only); 3-day publish-age cooldown once the pinned Cargo supports it (see `.cargo/config.toml`).

## Write code like this

The why behind these rules: [docs/functional-patterns.md](docs/functional-patterns.md).
Adding business logic? Load the `decider-core` skill (`.claude/skills/decider-core/`) first.

- Every domain is event-sourced: state is a fold of events (required; this template is not for CRUD).
- `domain` stays pure: `decide(state, command) -> Result<events>`, `evolve(state, event) -> Result<state>`. Time, ids and randomness come in as inputs.
- Make wrong states unrepresentable: enums for states, newtypes for ids and money, private fields.
- No `unwrap()`. `expect("…")` only in tests. Errors are values with stable codes.
- Every invariant in `specs/` has a property test and, for the core, a Kani harness with `kani::cover!`.
- Small units: functions ≤ 70 lines; split files before 800 lines.

## Comments

- Full sentences that say **why**: the reason, the constraint, the invariant. The code already says
  what it does.
- Describe the **end state**, never the journey. No "added", "changed", "previously", "now uses";
  history goes in the commit message or an ADR in `docs/adr/`.
- Every `const` and `static` gets a `///` line saying what it is and why it has that value.
- Public items get `///` docs: a one-line first sentence, then `# Errors` / `# Panics` where they
  apply; examples use `?`, not `unwrap()`.
- Never keep two values in sync with a comment ("same as X"); give the value one home and import it.
- `cargo xtask tidy` checks the constant docs and change-history openings; the rest is review.

## Owner-approved zones

- `contracts/` and `specs/`: draft changes only for **new behavior**, and only after the owner
  approves the edit (the session asks). A failing contract means the code changed behavior; fix the
  code, don't edit the contract.
- Dependencies and gates: `Cargo.toml` files, `xtask/`, `clippy.toml`, `.claude/`. Edits ask the
  owner first. To add a dependency, propose the crate, its docs.rs link and why std or existing
  deps don't do.
- `crates/domain/src/lib.rs` must keep its `no_std` and `deny(...)` lines; `cargo xtask tidy` fails
  without them.

## No-go zones (only a human changes these)

- `deny.toml`, `rust-toolchain.toml`, `.cargo/config.toml`, `xtask/layers.toml`, `.github/`.
- Merging PRs and changing repository settings (`gh pr merge`, `gh repo edit` are denied).
- Never weaken a gate, a property, a contract or a proof to make a change pass.

## Git

- Stage only the files you changed. Never `git add -A`, never force-push, never `--no-verify`.
- Never delete a file you didn't create without asking.

# Repository setup

The settings below live in GitHub and in your accounts, not in files, so the template can't apply
them. Do them when you create a project. Until branch protection is on, the human-ownership layer is
advisory.

## Checklist for a new project

1. **Create from the template:** *Use this template → Create a new repository*.
2. **Set ownership:** `repository` in `Cargo.toml`, the owner in `.github/CODEOWNERS` and `specs/`.
3. **Branch protection on `main`** (a ruleset):
   - Require a pull request before merging.
   - Require status checks: `gate`, `kani`, `lean`, `fuzz` and `mutants` (`aeneas (experimental)`
     stays advisory).
   - Require review from code owners.
   - Block force pushes and branch deletion.
   - Enable the **merge queue**; the CI workflow already runs on `merge_group`. Starting values:
     build concurrency 10, group size (maximum PRs per merge) 5, minimum group size 1, status-check
     timeout 35 minutes (a little above `kani`'s 30-minute job limit, the slowest job the queue
     runs). Raise
     concurrency and group size as the queue grows, shrink groups when their failure rate rises
     ([ci-budget.md](ci-budget.md#merge-queue-and-revert-as-volume-grows); the values are opinion).
   - **Plan note:** on a free personal account, rulesets and branch protection only work on
     **public** repositories. A private repository needs GitHub Pro, Team or an organization plan.
4. **Give agents their own identity:** a GitHub App or bot account for agent commits and PRs, with
   no admin rights and no merge rights. If agents push as the owner, "requires code-owner review"
   can't be enforced, because nobody can approve their own PR.
5. **Give the merge controller the only merge credential** (see [trusted-merge.md](trusted-merge.md)).
6. **Signed evidence:** GitHub artifact attestations work on public repositories or organization
   plans; on a private personal repository the CI steps skip and the evidence files
   (`evidence.json` from `gate`, `bundle.json` from `evidence-bundle`) are uploaded unsigned.
7. **Actions are pinned to full commit SHAs** with the release in a trailing comment
   (`actions/checkout@<sha> # v7.0.1`). Update them on purpose, in their own PR, to the latest
   release that is at least 3 days old (the cooldown rule below applies to actions too); the three
   sibling templates use the same action versions.
8. **Secrets:** agents run without production credentials, with short-lived scoped tokens and
   egress limited to crates.io, docs.rs and GitHub. Never put secrets in the repository.

## Starting a new project

Everything below encodes the example ledger. Replace or delete each item when your domain replaces
it; `cargo xtask ci` tells you what you missed (spec evidence names functions that no longer exist,
tidy names missing paths and required lines).

**The domain and its intent** (owner-approved):

- `specs/ledger.md` → `specs/<domain>.md`. Keep an invariant with the id `replay-matches`:
  `cargo xtask spec-evidence` requires that id in every spec, because every domain is
  event-sourced. You don't replace the requirement; point the row at your domain's own replay
  property.
- `contracts/ledger/basic.scenario` → `contracts/<domain>/`, with a runner like
  `crates/domain/tests/it/contracts.rs`.
- The owner in `specs/<domain>.md` and every line of `.github/CODEOWNERS`; `repository` in
  `Cargo.toml`; the copyright line in `LICENSE`.

**The code and its evidence:**

- `crates/domain/src/` (account, command, event, money, error), its properties in
  `crates/domain/tests/it/properties.rs` and the shell's simulation in
  `crates/app/tests/it/simulation.rs`.
- `crates/cli/` (the text parser) and its fuzz target `fuzz/fuzz_targets/parse_command.rs`.
- `crates/domain/src/proofs.rs` (Kani harnesses).
- `verification/lean-model/` and `crates/domain/tests/it/lean_oracle.rs` (the Lean model and the
  differential test).
- `verification/aeneas/` (the Aeneas translation and proofs).
- `.claude/skills/decider-core/SKILL.md` and its eval cases in
  `.claude/skills/decider-core/eval/cases.md`: the cases name ledger commands, so rewrite them for
  your domain. `cargo xtask skill-eval` grades against this repository's own error codes, so it
  follows your domain without changes.
- If you rename `crates/domain`: `REQUIRED_LINES` in `xtask/src/tidy.rs`, `xtask/layers.toml`,
  the `exclude_globs` in `.cargo/mutants.toml`, the `-p domain` arguments in
  `.github/workflows/ci.yml`, and the codemap in `ARCHITECTURE.md`.

**Dropping a verification layer you don't need.** Fewer layers is a legitimate choice for a domain
where a wrong answer is cheap; it is a gate change, so the owner makes it in its own PR, and every
spec row that names the dropped evidence needs new evidence first.

| Drop | Delete | CI job | Required check |
|---|---|---|---|
| Kani | `crates/domain/src/proofs.rs`, its `mod proofs` in `crates/domain/src/lib.rs`, the `cfg(kani)` line in `Cargo.toml`, the `exclude_globs` entry in `.cargo/mutants.toml` | `kani` in `ci.yml`, and `kani` from `evidence-bundle`'s `needs` and arguments | remove `kani` |
| Lean model | `verification/lean-model/`, `crates/domain/tests/it/lean_oracle.rs` and its `mod` line | `lean` in `ci.yml`, and `lean` from `evidence-bundle` | remove `lean` |
| Aeneas | `verification/aeneas/` | `.github/workflows/aeneas.yml` | none (advisory) |
| Lean and Aeneas both | also `verification/check-axioms.sh` | as above | as above |

Keep `gate`, `fuzz` and `mutants`: they cost minutes and need no proof skills.

## Local tools

```bash
rustup toolchain install                       # the pinned toolchain
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli
cargo install --locked cargo-mutants           # optional locally; CI runs it on PRs
cargo install --locked kani-verifier && cargo kani setup   # optional locally; CI runs it
```

## Toolchain and supply chain

- Bump `rust-toolchain.toml` and `rust-version` on purpose, together, in their own PR.
- **Cooldown rule (same in all three templates):** never resolve a dependency version published
  less than **3 days** ago, set in the package manager's own config, with a documented override
  for an urgent security patch. Hijacked releases are often pulled within hours (arrayref 0.3.10
  was live for 86 minutes), and the supply-chain research behind these templates recommends 2–3
  days (guideline). Here: `.cargo/config.toml` carries the
  3-day setting as a comment, because Cargo 1.99 still needs a nightly flag
  (`-Zmin-publish-age`) and warns on every command; turn it on when the pinned toolchain is a
  release where it is stable. The siblings set it in `uv.toml` and `pnpm-workspace.yaml`.
- New dependencies are a human decision: an agent proposes the crate, its docs.rs link and why std
  or existing dependencies don't do. Consider `cargo vet` for audited dependencies on critical
  projects.
- `build.rs` scripts and procedural macros run code at build time, so a malicious or typo-squatted
  crate runs before any review. Run agents in a sandbox (container or VM) without host secrets.

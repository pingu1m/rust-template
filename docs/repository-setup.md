# Repository setup

The settings below live in GitHub and in your accounts, not in files, so the template can't apply
them. Do them when you create a project. Until branch protection is on, the human-ownership layer is
advisory.

## Checklist for a new project

1. **Create from the template:** *Use this template → Create a new repository*.
2. **Set ownership:** `repository` in `Cargo.toml`, the owner in `.github/CODEOWNERS` and `specs/`.
3. **Branch protection on `main`** (a ruleset):
   - Require a pull request before merging.
   - Require status checks: `gate`, `kani` and `lean` (add `mutants` and `fuzz` once PRs are
     flowing; `aeneas (experimental)` stays advisory).
   - Require review from code owners.
   - Block force pushes and branch deletion.
   - Enable the **merge queue**; the CI workflow already runs on `merge_group`.
   - **Plan note:** on a free personal account, rulesets and branch protection only work on
     **public** repositories. A private repository needs GitHub Pro, Team or an organization plan.
4. **Give agents their own identity:** a GitHub App or bot account for agent commits and PRs, with
   no admin rights and no merge rights. If agents push as the owner, "requires code-owner review"
   can't be enforced, because nobody can approve their own PR.
5. **Give the merge controller the only merge credential** (see [trusted-merge.md](trusted-merge.md)).
6. **Signed evidence:** GitHub artifact attestations work on public repositories or organization
   plans; on a private personal repository the CI step skips and the evidence file is uploaded
   unsigned.
7. **Pin actions to commit SHAs** before relying on CI for anything sensitive; the template pins
   major version tags.
8. **Secrets:** agents run without production credentials, with short-lived scoped tokens and
   egress limited to crates.io, docs.rs and GitHub. Never put secrets in the repository.

## Local tools

```bash
rustup toolchain install                       # the pinned toolchain
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli
cargo install --locked cargo-mutants           # optional locally; CI runs it on PRs
cargo install --locked kani-verifier && cargo kani setup   # optional locally; CI runs it
```

## Toolchain and supply chain

- Bump `rust-toolchain.toml` and `rust-version` on purpose, together, in their own PR.
- When the pinned Cargo supports it, uncomment the 3-day publish-age cooldown in
  `.cargo/config.toml` (Cargo 1.99 still needs a nightly flag and warns on every command).
- New dependencies are a human decision: an agent proposes the crate, its docs.rs link and why std
  or existing dependencies don't do. Consider `cargo vet` for audited dependencies on critical
  projects.
- `build.rs` scripts and procedural macros run code at build time, so a malicious or typo-squatted
  crate runs before any review. Run agents in a sandbox (container or VM) without host secrets.

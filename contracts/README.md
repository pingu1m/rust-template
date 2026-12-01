# contracts/

Human-owned acceptance contracts. This is where the project's intended behavior is written down in
a form the machine can check.

- **Agents read these files and never change them.** `.claude/settings.json` denies edits here, and
  `.github/CODEOWNERS` requires the owner's review for any change.
- A failing contract means the code changed behavior. Fix the code, or open a **semantic-change** PR
  that changes the contract on purpose and says why.
- Every contract is linked from its spec package in `specs/`.

| Contract | Spec | Checked by |
|---|---|---|
| `ledger/*.scenario` | `specs/ledger.md` | `crates/domain/tests/it/contracts.rs` |

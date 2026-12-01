# contracts/

Human-owned acceptance contracts. This is where the project's intended behavior is written down in
a form the machine can check.

- **Agents read these files and change them only with the owner's say-so.** `.claude/settings.json`
  makes the agent ask before any edit here, and `.github/CODEOWNERS` requires the owner's review of
  any PR that changes them.
- A failing contract means the code changed behavior. Fix the code, or open a **semantic-change** PR
  that changes the contract on purpose and says why.
- Every contract is linked from its spec package in `specs/`.

| Contract | Spec | Checked by |
|---|---|---|
| `ledger/*.scenario` | `specs/ledger.md` | `crates/domain/tests/it/contracts.rs` |

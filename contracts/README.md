# contracts/

Human-owned acceptance contracts. This is where the project's intended behavior is written down in
a form the machine can check.

- **Agents read these files and change them only with the owner's say-so.** `.claude/settings.json`
  makes the agent ask before any edit here, and `.github/CODEOWNERS` requires the owner's review of
  any PR that changes them.
- A failing contract means the code changed behavior. Fix the code, or open a **semantic-change** PR
  that changes the contract on purpose and says why.
- Every contract is linked from its spec package in `specs/`.
- The scenario and event-corpus formats are shared with the Python template, so the same files
  check both cores.

| Contract | Spec | Checked by |
|---|---|---|
| `ledger/*.scenario` | `specs/ledger.md` | `crates/domain/tests/it/contracts.rs`, `replay-check` in the gate |
| `api/ledger.openapi.json` | the HTTP shell (`crates/http-api`) | `the_committed_contract_is_the_generated_document` (`crates/http-api/tests/it/contract.rs`, in the gate): the generated document must equal this file byte for byte |
| `events/ledger/v1/*.json` | the stored event format ([events/README.md](events/README.md)) | `crates/app/tests/it/corpus.rs`, `replay-check` in the gate; append-only (tidy) |

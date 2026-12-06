# Spec governance

**Status:** spec packages, contract scenarios, the owner-approval rule, the `spec-evidence` and
`spec-ears` gates, the change-request form, the spec and ADR templates and the `plans/` convention are in the
template. The spec-adequacy checks below are to **build** as the project grows.

## Why the spec is the thing humans own

Agents now write most proof text. AutoVerus solves over 90% of its benchmark tasks and VeruSAGE over
80% of 849 systems-proof tasks, but only *within a given specification*. Writing the right spec is
still weak: in one study only 35.6% of LLM-written specs that passed the verifier were actually
adequate, and 22.7% had no postcondition at all. Natural-language-to-TLA+ success was 16%. A
correct proof of a weakened spec proves nothing useful. So:

- **Humans approve meaning, once, and it is reused** across many PRs. Writing and reviewing a small
  spec takes about 40 minutes (CLEVER benchmark); spend that on durable contracts, never per PR.
- **Agents may draft spec changes only with the owner's approval,** and every spec change is a
  human-lane PR.
- **Even mature projects keep spec review human:** the Rust standard library's verification effort
  checks proofs in CI but relies on expert review to judge whether contracts are sufficient.

## From request to PR

Requests arrive through the change-request issue form
(`.github/ISSUE_TEMPLATE/change-request.yml`; blank issues are off). It asks for the relation, the
expected behavior as EARS lines (`WHEN <trigger> THE SYSTEM SHALL <response>`), the current
behavior or exact error, the area and the acceptance criteria. Why those fields: underspecified
issues cut agent success from 43.8% to 23.7%, and asking clarifying questions brought it from
22.4% back to 36.8% against a 41.6% fully-specified ceiling (study, preprint). Localization and
expected behavior help agents; long reports and prose repro steps don't (study, preprint).

The form works only in the web UI: `gh issue create` can't fill an issue form, and its
`--template` flag takes Markdown templates only. From the command line, write the form's headings
yourself and add the label by hand (create it first: [repository-setup.md](repository-setup.md)):

```bash
gh issue create --label needs-triage --title "<short title>" --body "$(cat <<'BODY'
### Relation to existing behavior
new behavior
### Expected behavior
WHEN <trigger> THE SYSTEM SHALL <response>
### Current behavior or exact error output
<what happens now>
### Where (files, module, spec id)
<crates/domain/src/<module>.rs, specs/<domain>.md#...>
### Acceptance criteria
- <a check someone can run>
### Out of scope
<what this does not change>
BODY
)"
```

**Triage.** If expected behavior, area or acceptance criteria are missing or contradict `specs/`,
the agent asks at most five targeted questions in the issue, labels it `needs-clarification`, and
stops. Then the relation decides the path, the way Rust decides "RFC or plain PR" ("changing shape
does not change meaning" needs no RFC; official):

| Relation | Spec change? | Plan file (`plans/`)? | Who approves |
|---|---|---|---|
| equivalence | no | only if it touches more than one crate | machine evidence |
| same contract | no | if it touches more than one crate | machine evidence |
| bug fix | no if the code is wrong; if the spec is wrong it is new behavior | no; a failing test first | machine evidence |
| new behavior | **yes, a separate spec PR merged first** | yes | spec owner (CODEOWNERS) |

A spec PR changes `specs/` and `contracts/` only; the implementation lands in later PRs against the
merged spec. For a new spec, the spec PR sets `**Status:** draft`, so the tests it names that
don't exist yet are pending rather than failing ([below](#the-spec-package)), and the
implementation PR sets it to `approved` once that evidence exists. A spec that is already
`approved` stays approved: the spec PR marks only the new version's rows and scenarios pending
([changing an approved spec](#changing-an-approved-spec)). Plans follow [plans/README.md](../plans/README.md).
Specs are tier-independent: they state meaning, never implementation steps. Tier-specific detail
belongs in the plan. Design decisions that change
structure, a dependency, an interface or a gate become ADRs (`docs/adr/0000-template.md`; the
triggers are in `AGENTS.md`). ADRs are cheap but nearly evidence-free on outcomes: about 63% of
5,800 open-source ADRs were created already "accepted", and links to quality were small (study).
So agents draft them as "proposed", a person accepts them, and each names the check that
enforces it.

**The decisive number.** Nobody has measured the share of PRs that keep an approved contract. The
nearest proxy: of 33,549 agent PRs on popular repositories, about 33% were labelled docs, test,
refactor, build, CI, chore, perf or style (meant not to change behavior), 24% fixes and 43%
features (study; the sum is our inference, from classifier labels). The PR template's
`Relation:` line is there so this repository measures its own share.

## The spec package

One file per domain in `specs/`. It holds: owner, status, version; the contract; every invariant
with the evidence that checks it; examples and counterexamples; assumptions. `contracts/` holds the
executable examples. `cargo xtask spec-evidence` fails if an invariant names evidence that doesn't
exist, or if the `replay-matches` invariant is missing.

**Draft and approved.** The status line decides how strict the check is:

| `**Status:**` | Evidence that doesn't exist yet | Everything else |
|---|---|---|
| `draft` | reported as `pending: ...`; the gate passes | strict: each row names evidence, `replay-matches` exists, names are unambiguous; no event corpus yet |
| `approved`, anything else, or none | fails the gate, except in a row marked `pending:` ([below](#changing-an-approved-spec)) | strict |

So the lifecycle is: the spec PR merges the spec as `draft` (green, with its pending list in the
gate log); the implementation PR writes the tests and sets `approved`, which makes the check
strict again. A spec can't be approved with evidence that doesn't exist, because that PR fails.
Two more rules keep the evidence honest whatever the status: a cited name must be declared once,
as `fn name` under `crates/` or, for a Lean theorem, `theorem name` in a `.lean` file under
`verification/` (Lake's `.lake` folders don't count; when a function and a theorem share a name,
the function is meant), and no two specs may cite the same name, so a new spec can't pass on
another domain's tests. An evidence cell is any cell under an `Evidence`, `Pinned by` (edge cases)
or `Check` (non-functional rows) header, so a test an edge case names must exist too. The gate's
`replay-check` reads the scenarios (`contracts/<spec>/`) and
corpus (`contracts/events/<spec>/`) of every spec that is not a draft, so a draft's scenarios wait
for the code that can run them.

A draft has no event corpus (`contracts/events/<domain>/`): stored events come with the code that
writes them, in the implementation PR. So a draft's Interfaces section names that folder without
backticks: tidy fails a backticked path that doesn't exist. The scenarios its rows cite are written
in the same spec PR, so they exist. replay-check fails a draft that has one, because a draft's
histories are not replayed, and setting a released spec back to draft would silently stop checking
them.

### Changing an approved spec

After release the spec stays `approved`, so replay-check and the contract tests keep running every
existing scenario and corpus folder through the PR. The spec PR (`specs/` and `contracts/` only)
writes the new version:

- **New rows:** start the Evidence cell with `pending:`. Only that row's missing evidence is
  pending; every unmarked row stays strict. A pending row whose evidence all exists fails the gate,
  so the implementation PR drops the marker.

  ```markdown
  | `R5` | WHEN a deposit exceeds 10000 THE SYSTEM SHALL ask for confirmation | pending: test `a_large_deposit_asks_first` |
  ```

- **A changed row:** keep the approved row as it is and add the new wording as a new pending row
  with its own id; the implementation PR deletes the old row and drops the marker. The approved row
  stays enforced until then.
- **The contract table and Terms:** they have no pending form, so a spec PR doesn't edit an
  existing row in them. Add the new version's row below the old one with `(pending)` at the start of
  its first cell (`` | (pending) `deposit N` | … | `not-open`, `zero-amount`, `over-limit` | ``) and
  leave the old row as it is; the implementation PR deletes the old row and the marker, and changes
  the tables that transcribe it (`expected` in `crates/domain/src/proofs.rs`, and `contractTable`
  in the Lean proofs with the formal model) with the code. Nothing checks these tables, so the
  Changes section names each such row.
- **New scenarios:** name them `contracts/<domain>/<name>.scenario.pending` and cite them by that
  path from a pending row; a `.pending` path counts as missing evidence, so an unmarked row can't
  lean on it. Neither replay-check nor the contract test runs them as contracts, and the contract
  test (`no_pending_scenario_holds_yet`) fails once the core satisfies one, so the implementation
  PR renames it to `.scenario` (and its citation). Never rename an existing scenario to `.pending`:
  it holds, so the same test fails.
- **Check the new rule against every existing scenario by hand.** The contract test only checks
  that a pending scenario does not hold yet; it cannot tell whether the new rule contradicts an
  existing scenario, because the rule has no code yet. So in the spec PR, for each new rejection
  code, `git grep` every scenario line with the same command and an `error` result, and check that
  the new code's place in the Rejected with order keeps that line's expected result; for a new
  limit, check that no accepted line in an existing scenario breaks it. A conflict is a spec
  question: change the new rule or its place in the order, never an existing scenario.
  `spec-review` checks this too.
- **A new event version's corpus folder** (`contracts/events/<domain>/v2/`) lands in the
  implementation PR, with the upcaster that reads it ([persistence.md](persistence.md)).
  A new event *type* needs no new version: its golden events are a new stream file in the existing
  version folder, with a new key in its `expected-state.json`
  ([persistence.md](persistence.md#event-versioning-and-upcasters)).

The implementation PR writes the evidence, drops every `pending:` marker, renames the pending
scenarios and their citations, and adds the corpus folder; the gate is then strict on the whole
spec again.

`cargo xtask spec-ears` fails if a requirement row is not one EARS sentence (`WHEN <trigger> THE
SYSTEM SHALL <response>`, or the WHILE, IF … THEN and WHERE forms) with exactly one SHALL, or if it
uses a weak word (ISO/IEC/IEEE 29148 terms to avoid). Split a requirement with two SHALL clauses
into two rows. A comma ends a WHEN, IF, WHILE or WHERE clause, so a list inside one is joined
with `or` or `and`; spec-ears names the comma when that is why a row fails. A `pending:` row is
checked like any other. The form check can't see meaning: an event row (`WHEN <command> arrives
THE SYSTEM SHALL record ...`) that leaves out the conditions its IF … THEN rows reject contradicts
them while passing. Write such a row as `WHEN <command> passes every check in its contract-table
row THE SYSTEM SHALL ...`, and state which code wins when several rules refuse one command (a
precedence row) instead of leaving the order implied. It also fails an approved spec that
still has a `[NEEDS CLARIFICATION` marker, and any spec with more than three; a marker inside an
HTML comment, like the template's instruction, doesn't count.

Keep specs small. Write invariants only for rules that would actually hurt if broken; a handful per
domain is right, dozens is a burden.

A new domain starts from `specs/_template.md`: requirement ids with EARS lines, the invariant table,
interfaces, non-functional rows (each with a number and a check), and a Changes section that lists
ADDED, MODIFIED and REMOVED requirement ids per version (OpenSpec's delta model; official). Copy the
formats, not the toolkits (Spec Kit, Kiro, OpenSpec): none publishes outcome evidence.
`cargo xtask spec-evidence` and `cargo xtask spec-ears` skip files whose names start with `_`.

## Copying another repository's contracts

When this service implements rules another repository owns (a shared domain, another service's
scenarios), copy that repository's files into `contracts/<domain>/` with a lock beside each one,
never retype them. A lock, `<name>.lock.json`, records the source repository, the full commit id,
the file's path there and the copy's SHA-256. Tidy (`xtask/src/contract_locks.rs`) hashes every
`*.lock.json` under `contracts/` against the copy beside it (named like the lock's `path`), so an
edited copy fails with the commit to copy from again; the sibling typescript-frontend-template runs
the same check. A disagreement is a spec question for the other repository's owner, never an edit
to the copy; update by copying again from a newer merged commit, as an owner-approved PR.

The copy, from the domain's folder in the other repository (here `OWNER/stock-api`, domain
`inventory`). The loop variable is `file`, never `path`: in zsh `path` is the array tied to
`PATH`, so assigning it breaks every command after it.

```bash
src=OWNER/stock-api
domain=inventory
commit=$(gh api "repos/$src/commits/main" --jq .sha)   # or the merged commit you reviewed
mkdir -p "contracts/$domain"
for file in $(gh api "repos/$src/contents/contracts/$domain?ref=$commit" \
    --jq '.[] | select(.name | endswith(".scenario")) | .path'); do
  name=$(basename "$file" .scenario)
  gh api "repos/$src/contents/$file?ref=$commit" -H 'Accept: application/vnd.github.raw' \
    > "contracts/$domain/$name.scenario"
  sha=$(shasum -a 256 "contracts/$domain/$name.scenario" | cut -d' ' -f1)
  printf '{\n  "source": "%s",\n  "commit": "%s",\n  "path": "%s",\n  "sha256": "%s"\n}\n' \
    "$src" "$commit" "$file" "$sha" > "contracts/$domain/$name.lock.json"
done
cargo xtask ci
```

## Two certificates

From the CLEVER benchmark design:

1. **The spec matches the approved intent** (equivalence to a trusted reference, or a human's
   approval).
2. **The implementation satisfies the spec.**

A PR that leaves approved specs unchanged needs only the second, and machines can check it. A PR
that changes a spec needs the first, which is a human decision.

## The spec-adequacy gate (to build)

Run on every spec change:

1. **No empty promises:** reject invariants with no postcondition, and specs written while the code
   was being changed by the same agent.
2. **Witnesses and reachability:** every precondition is satisfiable and every success and error
   path is reachable (`kani::cover!` in this template; `assert false` must fail).
3. **Behavioral probes:** approved valid runs are accepted; deliberately wrong outputs and forbidden
   transitions are rejected. Keep some probes hidden from the agent.
4. **Mutation:** mutate the implementation and check the spec rejects it; mutate the spec and check
   the test suite notices.
5. **Assumption inventory:** every `assume`, trusted function, axiom or stub; any growth is a
   trust-boundary change.

## How the reviewer sees a spec change

Show the changed clauses next to the inputs, outputs, errors and traces that are newly accepted or
rejected, and the requirement each clause comes from. Ask the reviewer to judge concrete scenarios,
not to approve prose.

## After approval

Approved specs still need production checks: turn the most important invariants into runtime
monitors, because implementations drift from models in ways tests miss.

# rust-template

A starting point for Rust projects where most code is written by AI agents and most changes should
merge on machine-checked evidence instead of a human reading the diff.

It is a small, working workspace (an example ledger) that already has the whole setup. It has two
siblings with the same spec, contract scenarios and evidence idea:
[`pingu1m/python-template`](https://github.com/pingu1m/python-template) and
[`pingu1m/typescript-frontend-template`](https://github.com/pingu1m/typescript-frontend-template).

- **A pure functional core** (`crates/domain`): `decide` and `evolve`, no I/O, total functions,
  wrong states unrepresentable, stable error codes.
- **A thin imperative shell** (`crates/app`) that owns every effect behind traits, a thin binary
  (`crates/cli`), a PostgreSQL event store (`crates/store-pg`) and a small HTTP service
  (`crates/http-api`) with OTLP telemetry and the API contract (`contracts/api/`).
- **Human-owned intent:** an approved spec package (`specs/ledger.md`) and executable acceptance
  scenarios (`contracts/`) that agents read but cannot change.
- **Evidence at several strengths:** property tests (proptest), contract scenarios, Kani proofs of
  the small rules (each harness proves in seconds; `cargo xtask kani` fails one whose `kani::cover!`
  Kani could not satisfy), mutation testing.
- **One gate:** `cargo xtask ci` runs fmt, clippy (`-D warnings`, pedantic + agent guardrails),
  nextest, doctests, rustdoc, cargo-deny, cargo-machete, cargo-shear, typos, squawk (when installed),
  replay-check, layer rules, tidy rules, spec
  evidence (every invariant names a test, proof or contract that exists) and the skill checks
  (every skill in `.agents/skills/` well formed, plus the offline half of the `decider-core` eval). CI also runs
  the Lean model with its differential test, a fuzz run and, when the core changes, the
  experimental Aeneas job; Kani proofs and mutation testing run after the merge
  ([landing rules](docs/landing.md)). In a generated project the Lean model and Aeneas are
  opt-in (Copier's `formal_model`, default off); Kani is always on
  ([ADR 0002](docs/adr/0002-formal-model-opt-in.md)).
- **An evidence file:** `cargo xtask evidence` writes `target/evidence/evidence.json`, binding gate
  results to the commit, toolchain, lockfile and policy files. The last CI job merges it with the
  results of every required job into `target/evidence/bundle.json`; CI signs both with artifact
  attestations.
- **Agent setup:** `AGENTS.md` (short index), `CLAUDE.md` (imports it), skills in `.agents/skills/`
  (building a lane, reviewing, moving a rule behind a frozen oracle, the decider core, specs and
  plans), `.claude/settings.json`
  (permissions plus hooks: check after every edit, clippy and tests before stopping; edits to the
  toolchain, supply-chain and CI files are denied, and nothing prompts, so unattended sessions
  don't stall; CODEOWNERS review guards contracts, specs, gates and agent config).
- **Supply chain:** crates.io only, licence allow-list, advisories, a 3-day publish-age cooldown ready to enable (commented in `.cargo/config.toml` until the pinned Cargo supports it),
  `--locked` everywhere.

## Which template?

| You are building | Start from |
|---|---|
| A backend or library where proofs pay off: money, permissions, protocols, anything where a wrong answer is expensive | **rust-template** (this one): Kani proofs on top of properties and mutation testing, plus an opt-in Lean model and Aeneas |
| A backend or library in Python, or a team that works in Python | [python-template](https://github.com/pingu1m/python-template): Hypothesis, CrossHair, mutmut and a Lean oracle |
| A browser frontend | [typescript-frontend-template](https://github.com/pingu1m/typescript-frontend-template): the same decider core in TypeScript, XState flows, Playwright and axe, Stryker |
| A backend plus a frontend | Two repositories, one backend template and the frontend template. Keep the `contracts/` scenarios the same in both, so both sides are checked against one set of approved examples |

All three are event-sourced, keep a pure core behind a thin shell, and put the spec and contracts
under human ownership. The two backends serve the same HTTP API and build a container image, but
none is deployed anywhere yet (see the lifecycle map in [`docs/README.md`](docs/README.md)).

## The engineering manual

[`docs/README.md`](docs/README.md) is the single source of truth for the whole approach, inside and
outside the repository: the verification stack, the functional patterns, how most PRs merge on
evidence (lanes, merge controller, audits, metrics), spec governance, the GitHub settings you must
configure, the CI budget, delivery metrics
([`docs/delivery-metrics.md`](docs/delivery-metrics.md)), deeper verification (Verus, Lean,
simulation), agent setup, security, agent cost, team roles, release, persistence, operations,
upgrades, and the research behind it. Its lifecycle map lists every stage of a project's life and
whether the template covers it, documents it only, or leaves it to build.

## Use it for a new project

Adopting it in an existing repository instead? See
[`docs/template-sync.md`](docs/template-sync.md#adopting-the-template-in-an-existing-repository).
New to the repository? Start with [`docs/onboarding.md`](docs/onboarding.md). The full checklist,
including every file that encodes the example ledger, is in
[`docs/repository-setup.md`](docs/repository-setup.md#starting-a-new-project).

1. Generate the project with Copier (not GitHub's template button, which loses template updates;
   why this exact command: [`docs/template-sync.md`](docs/template-sync.md#creating-a-project)):

   ```bash
   uvx --from 'copier==9.19.1' copier copy --vcs-ref HEAD git@github.com:pingu1m/rust-template.git <dest>
   ```

   It asks for the project name, the owner and two options, and the new project passes its own
   gate as generated:

   | Option | Default | Pick the other answer when |
   |---|---|---|
   | `formal_model` | false | the rules have an objective, slow-changing spec and a mistake is expensive: you get a Lean model and Aeneas ([ADR 0002](docs/adr/0002-formal-model-opt-in.md)) |
   | `delivery` | prototype: the software has not proven its value yet. No external CI; the author reviews their own change against the definition of done; `just test` runs the gate on a clean commit, `just release` ships it ([`docs/dev-flow.md`](docs/dev-flow.md)); the dev build and the deployed build are each used once for real ([`docs/prototype-flow.md`](docs/prototype-flow.md)) | `gated`: CI, pull requests, review. Switch once real users, money or a second person depend on it |

   Install the tools below and the git hooks once per clone with `cargo xtask hooks`
   (people only: agents never install, skip or edit hooks, and never use `--no-verify`).
2. Rename the example domain in one PR: `cargo xtask rename <name>`, `cargo fmt --all`, the gate.
3. Merge your spec as a spec PR with `**Status:** draft`, then replace the ledger with your domain
   in the implementation PR and set the spec to `approved`, keeping the shape: pure
   `decide`/`evolve` in `domain`, effects in `app`, scenarios in `contracts/`, properties and Kani
   harnesses for each invariant.
4. Configure GitHub as described in [`docs/repository-setup.md`](docs/repository-setup.md): branch
   protection with the `gate`, `kani`, `fuzz` and `mutants` checks (and `lean` with the formal
   model), code-owner review, the merge queue, and a separate identity for agents. A private repository on a free plan can't
   enforce any of it; that page says what to do instead.

## Tools

```bash
rustup toolchain install          # the pinned toolchain from rust-toolchain.toml
cargo install --locked cargo-nextest cargo-deny cargo-machete typos-cli cargo-shear@1.14.1
cargo install --locked prek@0.6.0   # git hooks; they also need gitleaks 8.30.1 on PATH, as CI
cargo xtask hooks                                 # once per clone (people, never agents)
cargo install --locked cargo-mutants              # optional locally; CI runs it after merges
cargo install --locked kani-verifier && cargo kani setup   # optional locally; CI runs it after merges
```

## Commands

```bash
cargo xtask ci          # every gate; stop at the first failure (--keep-going: run them all)
cargo xtask evidence    # every gate; write target/evidence/evidence.json
cargo xtask fast        # clippy, tests, cargo shear (the Stop hook and git pre-push run this)
cargo xtask hooks       # install the git hooks (prek install); once per clone
cargo xtask layers      # dependency direction and core purity
cargo xtask tidy        # file size, lint-exception reasons, to-do markers, constant docs,
                        # history and commented-out comments, required lines, doc and
                        # plan paths, invisible characters, AGENTS.md length
cargo xtask spec-evidence   # every invariant in specs/ names evidence that exists
cargo xtask spec-ears   # every requirement row in specs/ is one EARS sentence
cargo xtask plan-tier   # every cheap-tier plan has allowed files, stop conditions, done-when lines
cargo xtask skill-eval  # every skill well formed; decider-core eval graded on this repository
cargo xtask rename NAME # rename the example domain everywhere (a new project's first PR)
cargo xtask kani        # prove the core's obligations, as the kani job does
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

See the status notes in [`docs/`](docs/README.md): each page says what is in the template and what
you build or configure.

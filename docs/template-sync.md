# Template sync

**Status:** built: `copier.yml` makes this repository a Copier template, and the
`generated-project` CI job (`.github/workflows/generated-project.yml`) generates a project from each
change to the files Copier reads and runs that project's own gate. **Needs the owner:** tagged
releases (`v0.1.0` first); until a tag exists, create projects from `HEAD` (below) and
`copier update` has no release to move to.

GitHub's "Use this template" button gives a project one squashed commit with unrelated history, so
it can never merge later template changes (official: GitHub docs). Copier records the template
version a project was made from and, on update, regenerates the old and the new version and
re-applies the project's own changes, writing conflicts as `.rej` files or inline (official: Copier
docs).

## What is templated

Only files ending in `.jinja` (`_templates_suffix: ".jinja"`); everything else is copied as it is,
so this repository stays a runnable, gated project. Four questions:

| Question | Default | Used in |
|---|---|---|
| `project_name` | the destination folder's name | the project README's title |
| `owner` | none: you must answer | the owner lines of CODEOWNERS, `LICENSE` and `ops/slo.yaml`, and the project README |
| `formal_model` | false | whether the project gets the Lean model and Aeneas: their folders, the Lean oracle test, the `lean` job, `aeneas.yml`, the spec's Lean row and the Lean parts of `AGENTS.md` and `verification/TRUSTED-BASE.md` ([ADR 0002](adr/0002-formal-model-opt-in.md)) |
| `delivery` | prototype | how changes ship. `prototype` (the default, the dev-flow standard in `docs/dev-flow.md`), for software that has not proven its value yet: no `.github/workflows/` and no pull-request form; `docs/prototype-flow.md`; the pre-push hook runs `cargo xtask ci`; and the delivery parts of `AGENTS.md`, the README and `verification/TRUSTED-BASE.md` say the author reviews and two real runs prove the change. `gated`: GitHub CI, pull requests and review before merge, as this repository does. Leave prototype with `copier update --data delivery=gated` once real users, money or a second person depend on it |
| `kind` | service | what the project ships. `service`: the example ledger as a running service, as this repository is. `library`: a crate others depend on ([library.md](library.md)): no `crates/store-pg`, `crates/http-api`, migrations, `.sqlx/`, OpenAPI contract, Dockerfile, `store-integration` or `package` job and no `Cargo.lock` (make one with `cargo generate-lockfile`); caret ranges, `rust-version` stable minus two with an `msrv` job, `MIT OR Apache-2.0` with `LICENSE-APACHE`, the library lints, and the library rows of `AGENTS.md` ([ADR 0003](adr/0003-library-kind.md)) |

`owner` has no default on purpose: pressing Enter must not make the template's author the owner of
a new project. The project README is its own short page (name, setup steps, commands, links),
rendered from the README twin; this repository's `README.md` is the template's pitch and doesn't
reach projects. CODEOWNERS, `LICENSE`, `ops/slo.yaml`, `AGENTS.md`, the example spec in `specs/`,
`verification/TRUSTED-BASE.md`, `ci.yml`, `verify-main.yml`, `.pre-commit-config.yaml` and
`crates/domain/tests/it/main.rs` and `Cargo.toml` each have a twin ending in `.jinja` next to them: Copier renders
the twin to the plain file's path and skips the plain file. Each twin must render, with this
repository's own answers (`formal_model` true, `delivery` gated, `kind` service), to its plain file byte for byte,
every `.jinja` file must be one of the listed twins or Copier's own, and the README twin must start with the project name, link only to
files that exist and never mention GitHub's template button; `cargo xtask tidy` checks all of it
(`xtask/src/template_copies.rs`). Copier leaves out `copier.yml` and the twins, so in a project
that check skips itself. Don't list a twinned path in `_exclude`: Copier matches exclusions
against the rendered path, so that drops the rendered file too.

A twin's answer-dependent lines sit between whole-line tags: `{% if formal_model %}`,
`{% if not formal_model %}`, `{% if delivery == 'prototype' %}`, `{% if delivery != 'prototype' %}`,
`{% if kind == 'library' %}`, `{% if kind != 'library' %}`, `{% else %}` and `{% endif %}`, each alone on its line (they nest), which
`_envops` (`trim_blocks`, `lstrip_blocks`) removes without a trace. A stretch holding `${{ }}`
(GitHub expressions) or other braces starts with `{% raw %}` at the start of its first line and
ends with a `{% endraw %}` line. tidy's renderer understands exactly these forms; the
`generated-project` workflow renders every pair of answers with real Copier.

`.github/CODEOWNERS` ends with a `# Template only` block (paths a project never gets, such as
`copier.yml`, the twins and `generated-project.yml`); its twin stops before that block, and tidy
fails if the twin names an excluded or `.jinja` path (a path one `kind` leaves out may sit inside
that kind's `{% if %}` block). In a project generated with `formal_model`
false, tidy lets `docs/` name the formal-model paths, because they point at the template; the list
is `FORMAL_MODEL_PATHS` in `xtask/src/template_copies.rs`, tested against `copier.yml`. The same
goes for the paths a `delivery` answer leaves out: `PROTOTYPE_PATHS` (the workflows and the
pull-request form) and `GATED_PATHS` (`docs/prototype-flow.md`), and for the `kind` answer:
`LIBRARY_PATHS` (the service shell, its contract, the image and `Cargo.lock`) and `SERVICE_PATHS`
(`LICENSE-APACHE`).

The example domain's name and every name made from it (the spec, scenarios, corpus, API
contract, binaries, environment variables, telemetry, image tag, Lean model) are not templated, so
the template stays a runnable project. Rename them all in one command, `cargo xtask rename <name>`,
when you start ([repository-setup.md](repository-setup.md#starting-a-new-project)). The owner in
the example spec is on that checklist too.

## Creating a project

```bash
uvx --from 'copier==9.19.1' copier copy --vcs-ref HEAD git@github.com:pingu1m/rust-template.git <dest>
```

Copier asks the five questions. Without a terminal (an agent, a script, CI) it stops with
`Interactive session required`, so answer on the command line instead, as the `generated-project`
job does:

```bash
uvx --from 'copier==9.19.1' copier copy --defaults --data owner=<you> --data formal_model=false \
  --vcs-ref HEAD git@github.com:pingu1m/rust-template.git <dest>
```

`--defaults` takes each question's default, and `owner` has none, so `--defaults` without
`--data owner=<you>` ends in a Python traceback whose last line is `ValueError: Question "owner"
is required`: that is the missing owner, nothing else. `formal_model=true` gives the Lean model and
Aeneas; `delivery=prototype` gives the prototype flow (no external CI, author review, two real
runs); `kind=library` gives a library ([library.md](library.md)), whose first step is
`cargo generate-lockfile` and a commit.

- **The SSH URL, not `gh:pingu1m/rust-template`.** Copier expands `gh:` to an HTTPS URL, which
  fails for a private repository unless git has stored HTTPS credentials. The SSH URL uses your
  SSH key, like `git clone` does.
- **`--vcs-ref HEAD` until the owner tags a release.** No tag exists yet, so `--vcs-ref v0.1.0`
  fails with `invalid reference`; `HEAD` is the default branch's latest commit. Once `v0.1.0`
  exists, use `--vcs-ref v0.1.0`, or drop the flag to get the latest tag, so the project records a
  release `copier update` can move from.
- **Generate from the URL, never from a local clone.** `.copier-answers.yml` records the source
  as `_src_path`; a local path there means `copier update` can't find the template later.
- `uvx --from 'copier==9.19.1' copier` runs the pinned Copier on any uv version (9.19.1 was
  released on 2026-10-13); older uv releases don't accept `uvx copier==9.19.1`.

Then commit the generated project as the first commit on `main`, with `.copier-answers.yml`; never
edit that file by hand (official: Copier docs). The project passes its own gate untouched: the
`generated-project` job checks exactly that. The next steps (rename, spec PR, implementation PR)
are in [repository-setup.md](repository-setup.md#starting-a-new-project).

## The monthly update

Run this in each project once a month, by hand or from a scheduled workflow (not shipped; the
template has no scheduled update job):

```bash
uvx --from 'copier==9.19.1' copier check-update   # exit code says whether a newer tag exists
git switch -c template-update
uvx --from 'copier==9.19.1' copier update --defaults --conflict rej
git status                                      # resolve every *.rej file, then delete it
cargo xtask ci
```

Open the result as one PR. It changes gates, CI or policy files, so it is lane D. Keep updates
small by tagging the template often: one team running about 190 repositories on one Copier template
found that update PRs needing real work go stale, with action pins also bumped by the update bot as
the largest conflict source (study, self-reported). If an update goes wrong, `copier recopy`
renders the template over the project again with the recorded answers, without the three-way
merge: a last resort that discards local edits to templated files.

## Adopting the template in an existing repository

Copier makes new projects. Over an existing repository it would overwrite files, and its
three-way update needs a project that Copier made, so for a brownfield repository adopt by hand
and record where you started: in December 2026 Vela (486,000 lines) adopted the whole template
this way, never ran Copier, and wrote the template commit it adopted (082ef48) in its adoption
ADR. Later template changes come over by reading the template's log from that commit and porting
what applies, as a normal change. Copier can't do more for such a repository, and a dry
`copier update` in a scratch worktree only shows the files that differ.

Pick a profile and write it in the ADR:

| | Greenfield strict (a new project) | Brownfield ratchet (an existing repository) |
|---|---|---|
| Workspace lints | All of `Cargo.toml`'s, `-D warnings` from the first commit | Keep the repository's own clippy config; add the template's lints one at a time, each with a ratchet. Vela did not adopt the 70-line function limit, the ban on bool parameters or docs on every public item: on its size they cost more than they caught |
| tidy rules | Hold today | Each rule a ratchet over old violations ([large-scale-change.md](large-scale-change.md#ratchets-for-old-debt)): new violations fail at once, the baseline only shrinks |
| Pure core | `crates/domain` from the start | A new `no_std` core crate, filled command by command behind frozen-oracle tests ([large-scale-change.md](large-scale-change.md#moving-rules-without-changing-behavior)) |
| Specs and contracts | Written before the code | One spec per area, describing today's behavior; a behavior that looks wrong is a question for the owner, not a fix |
| Kani | On the core | On the small rules that prove in seconds; parked otherwise ([deeper-verification.md](deeper-verification.md#slow-kani-harnesses)) |
| Template sync | `copier update` | Record the adopted template commit; port later changes by hand |

## Needs the owner

- Tag `v0.1.0`, then tag after every merged change to shared docs, CI or gates.
- Decide whether projects get a scheduled update workflow from the template.

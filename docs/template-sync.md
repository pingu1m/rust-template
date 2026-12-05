# Template sync

**Status:** built: `copier.yml` makes this repository a Copier template. **Needs the owner:** tagged
releases (`v0.1.0` first); until a tag exists, `copier update` has no release to move to.

GitHub's "Use this template" button gives a project one squashed commit with unrelated history, so
it can never merge later template changes (official: GitHub docs). Copier records the template
version a project was made from and, on update, regenerates the old and the new version and
re-applies the project's own changes, writing conflicts as `.rej` files or inline (official: Copier
docs).

## What is templated

Only files ending in `.jinja` (`_templates_suffix: ".jinja"`); everything else is copied as it is,
so this repository stays a runnable, gated project. Two questions:

| Question | Default | Used in |
|---|---|---|
| `project_name` | `rust-template` | the README title (`README.md.jinja`) |
| `owner` | `pingu1m` | every line of `.github/CODEOWNERS.jinja` |

Copier renders each `.jinja` twin to the path of the plain file next to it and skips the plain
file, so a project gets the rendered copy. The twin must render, with the defaults, to the plain
file byte for byte; `cargo xtask tidy` fails when the two drift (`xtask/src/template_copies.rs`).
Don't list a twinned path in `_exclude`: Copier matches exclusions against the rendered path, so
that drops the rendered file too. `specs/`, the crate names and `Cargo.toml` metadata are not
templated: rename them by hand when you start
([repository-setup.md](repository-setup.md#starting-a-new-project)).

## Creating a project

```bash
uvx --from copier==9.19.1 copier copy --vcs-ref v0.1.0 gh:pingu1m/rust-template my-service
```

Commit the generated `.copier-answers.yml`; never edit it by hand (official: Copier docs).

## The monthly update

Run this in each project once a month, by hand or from a scheduled workflow (not shipped; the
template has no scheduled update job):

```bash
uvx --from copier==9.19.1 copier check-update   # exit code says whether a newer tag exists
git switch -c template-update
uvx --from copier==9.19.1 copier update --defaults --conflict rej
git status                                      # resolve every *.rej file, then delete it
cargo xtask ci
```

Open the result as one PR. It changes gates, CI or policy files, so it is lane D. Keep updates
small by tagging the template often: one team running about 190 repositories on one Copier template
found that update PRs needing real work go stale, with action pins also bumped by the update bot as
the largest conflict source (study, self-reported). If an update goes wrong, `copier recopy`
renders the template over the project again with the recorded answers, without the three-way
merge: a last resort that discards local edits to templated files.

## Needs the owner

- Tag `v0.1.0`, then tag after every merged change to shared docs, CI or gates.
- Decide whether projects get a scheduled update workflow from the template.

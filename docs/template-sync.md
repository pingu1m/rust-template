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
so this repository stays a runnable, gated project. Two questions:

| Question | Default | Used in |
|---|---|---|
| `project_name` | the destination folder's name | the project README's title |
| `owner` | none: you must answer | the owner lines of CODEOWNERS, `LICENSE` and `ops/slo.yaml`, and the project README |

`owner` has no default on purpose: pressing Enter must not make the template's author the owner of
a new project. The project README is its own short page (name, setup steps, commands, links),
rendered from the README twin; this repository's `README.md` is the template's pitch and doesn't
reach projects. CODEOWNERS, `LICENSE` and `ops/slo.yaml` each have a twin ending in `.jinja` next
to them: Copier renders the twin to the plain file's path and skips the plain file. Each twin must
render, with this repository's own answers, to its plain file byte for byte, and the README twin
must start with the project name, link only to files that exist and never mention GitHub's
template button; `cargo xtask tidy` checks all of it (`xtask/src/template_copies.rs`). Copier
leaves out `copier.yml` and the twins, so in a project that check skips itself. Don't list a
twinned path in `_exclude`: Copier matches exclusions against the rendered path, so that drops the
rendered file too.

The example domain's name (`ledger`) and every name made from it (the spec, scenarios, corpus, API
contract, binaries, environment variables, telemetry, image tag, Lean model) are not templated, so
the template stays a runnable project. Rename them all in one command, `cargo xtask rename <name>`,
when you start ([repository-setup.md](repository-setup.md#starting-a-new-project)). The
`repository` URL in `Cargo.toml` and the owner in the example spec are on that checklist too.

## Creating a project

```bash
uvx --from 'copier==9.19.1' copier copy --vcs-ref HEAD git@github.com:pingu1m/rust-template.git <dest>
```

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

## Needs the owner

- Tag `v0.1.0`, then tag after every merged change to shared docs, CI or gates.
- Decide whether projects get a scheduled update workflow from the template.

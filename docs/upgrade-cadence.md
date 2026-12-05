# Upgrade cadence

**Status:** the Renovate policy (`renovate.json`), `cargo deny`, the action pins and `copier.yml`
are in the template. Cargo has no stable publish-age floor yet (below). Tagged template releases
are not: the owner tags `v0.1.0` first ([template-sync.md](template-sync.md)).

| What | Rule | Why |
|---|---|---|
| Dependency cooldown | Renovate waits **3 days** before proposing a release (`renovate.json`); security updates skip the wait. Cargo can't enforce a floor of its own yet, so the bot's wait is the only one, and a person running `cargo update` bypasses it | Every malicious release named in 2026 was pulled within about 3 hours (arrayref 0.3.10 was live 86 minutes; read once), and 8 of 10 attacks in one small sample had windows under a week (opinion, small sample); 3 days is the Dependabot and Renovate default (official). The rule "bot wait = package-manager floor" is in [repository-setup.md](repository-setup.md#toolchain-and-supply-chain) |
| Cargo's own floor | Turn it on when a stable Cargo release has it. The publish-age cooldown is nightly-only through Cargo 1.100 (official: Cargo changelog); `.cargo/config.toml` carries the intended setting as a comment | A claim that it stabilised in 1.100 was refuted against the changelog |
| Dependency PRs | One crate per PR (no groups except actions). Patch updates of 1.0+ crates may automerge after every required check (lane A); majors and `proptest` never automerge. Lock-file maintenance is off: Renovate exempts it from its own age gate, and Cargo has no floor to catch it (official) | Small bumps revert cleanly; a tool bump changes what is checked |
| Rust toolchain | Bump `rust-toolchain.toml` and `rust-version` together, once per 6-week release, after the cooldown, in their own lane-D PR; Renovate leaves the file alone | Only the latest stable is supported (official: the Rust book) |
| GitHub Actions | Pinned to commit SHAs; Renovate bumps them weekly as one group, never automerged; the same release in all three templates | A tag can move; a SHA can't |
| The template itself | Tag a release at least monthly (no tag yet; see below) | Big update PRs go stale (study, self-reported) |

## Keeping projects in step with the template

A repository created with GitHub's "Use this template" starts as one commit with unrelated history,
so it can never merge template updates (official). This template is a Copier template
(`copier.yml`): `copier update` regenerates the old and new template versions, re-applies the
project's own changes and writes conflicts inline (official). Each project runs the monthly update
in [template-sync.md](template-sync.md) and opens one update PR; tagged releases are still to come.
One team runs
about 190 repositories on one Copier template this way and found that update PRs that take real
work "just become stale", with pinned actions that the update bot also bumps as the larger conflict
source (study, self-reported): tag often, and let the template and Renovate share one preset.

Language-neutral pages (this one, `trusted-merge.md`, `delivery-metrics.md`, `security.md`,
`team.md`, ...) should have one source and a hash check in each gate; until then, change them in all
three templates in the same week.

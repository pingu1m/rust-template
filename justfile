# The dev and release flow, the same commands in every project (docs/dev-flow.md). Exit codes:
# 0 ok, 1 check failed, 2 bad usage, 10 host profile or config missing, 11 untested or dirty tree,
# 12 main moved (rebase and test again), 13 deployed but unhealthy, rolled back, 14 released but
# some fleet hosts are not on the tag.
# The checks themselves are `cargo xtask` (AGENTS.md); these recipes wrap them.

set positional-arguments

export PROJECT := "rust-template"

# List the recipes
default:
    @just --list --unsorted

# Format and lint checks, no build of the project; before a commit, on a dirty tree too
lint-fast:
    @scripts/dev/lint-fast

# The full gate on a clean committed tree; stamps HEAD as tested
test:
    @scripts/dev/test

# The slow lane on the Linux build host (ws2) over ssh; --attest records the pass for release; --here runs it here
test-slow *args:
    @scripts/dev/test-slow "$@"

# Advisory self-review by one Codex model (gpt-6-luna) against TASK's definition of done
review *task:
    @scripts/dev/review "$@"

# Ship the tested HEAD: push main and tag vX.Y.Z atomically, deploy to the fleet, canary first
release:
    @scripts/dev/release

# Put the release tag on HEAD on this machine: build, verify, back up, swap, health-check, roll back
deploy *role:
    @scripts/dev/deploy "$@"

# What runs on this machine (--json for machines)
status *args:
    @scripts/dev/status "$@"

# Follow this machine's logs
logs *role:
    @scripts/dev/logs "$@"

# Put the previous release back on this machine and health-check it (--restore BACKUP for an older schema)
rollback *role:
    @scripts/dev/rollback "$@"

# `just host init`: write this machine's host profile (~/.config/<project>/host.toml) and fleet
host *args:
    #!/usr/bin/env bash
    set -euo pipefail
    [ "${1:-}" = init ] || { echo "just host: usage: just host init [flags]" >&2; exit 2; }
    shift
    exec scripts/dev/host-init "$@"

# How the last nightly slow run ended (no timer in this project)
nightly:
    @scripts/dev/nightly

# Check this project keeps the dev-flow contract (scripts/dev/VERSION); --update VERSION copies another reference
conform *args:
    @scripts/dev/conform "$@"

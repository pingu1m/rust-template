# shellcheck shell=bash
# What the dev-flow commands (scripts/dev/, docs/dev-flow.md) need to know about this project:
# its gate, its slow lane, its roles and how each is built and started. The rest of scripts/dev is
# the same in every project made from Felipe's templates; this file is the project's own.

# Tools `just test` checks for before it starts (git and gitleaks are always checked).
GATE_TOOLS="cargo cargo-nextest cargo-deny cargo-shear typos"

# Migration files named before ids became the UTC minute they were written; every newer file is
# YYYYMMDDHHMM_name.sql (scripts/dev/migrations-check).
MIGRATIONS_LEGACY="0001_events.sql"

# The roles a machine can run. server: the ledger HTTP service (crates/http-api).
ROLES_AVAILABLE="server"

# lint_fast: format and lint checks that build nothing of the project (xtask is the tool).
lint_fast() {
    cargo fmt --all --check && typos && cargo xtask tidy
}

# gate: every check and every fast test (`cargo xtask ci`, what CI runs in a gated project).
gate() { cargo xtask ci; }

# slow: the slow lane: the gate, then the Kani proofs of the core (docs/prototype-flow.md lists
# the other slow checks to run by hand for what a change touches).
slow() { cargo xtask ci && cargo xtask kani; }

default_port() { printf '18080\n'; }
default_data_dir() { printf '\n'; }

# health_url ROLE PORT: what answers 2xx when the role is up.
health_url() { printf 'http://127.0.0.1:%s/accounts/health-probe\n' "$2"; }

# version_url_of ROLE PORT: `GET /version` names the commit the service runs (LEDGER_COMMIT, from
# deploy's RELEASE_COMMIT); `just host init` writes it as version_url, so a deploy is healthy only
# when the commit it built is the one answering.
version_url_of() { printf 'http://127.0.0.1:%s/version\n' "$2"; }

# build_role ROLE SOURCE OUT: build ROLE from the exported tag in SOURCE into the release folder
# OUT. The cargo target folder is kept between deploys, so a release rebuilds only what changed.
build_role() {
    (cd "$2" && SQLX_OFFLINE=true CARGO_TARGET_DIR="$DATA_HOME/cache/target" \
        cargo build --release --locked --package http-api --bin ledger-http) || return 1
    mkdir -p "$3/bin"
    cp "$DATA_HOME/cache/target/release/ledger-http" "$3/bin/"
}

# start_command ROLE PORT DATA_DIR: the command line that runs ROLE from its release folder.
# Without LEDGER_DATABASE_URL (a cofre key) the service keeps events in memory.
start_command() {
    printf 'env LEDGER_LISTEN=127.0.0.1:%s LEDGER_COMMIT="$RELEASE_COMMIT" LEDGER_TAG="$RELEASE_TAG" ./bin/ledger-http serve\n' "$2"
}

# The compose runtime: the Dockerfile's image (ledger-http on 0.0.0.0:8080), told its commit and tag.
image_build() { docker build --quiet --tag "$3" "$2" >/dev/null; }
container_port() { printf '8080\n'; }
container_env() { printf 'LEDGER_COMMIT=%s\nLEDGER_TAG=%s\n' "$RELEASE_COMMIT" "$RELEASE_TAG"; }

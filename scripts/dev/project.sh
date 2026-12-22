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

# gate_quick: what `just test` runs when the commit that passed was only rebased over files it does
# not touch: format, typos, tidy, and every target still compiles and lints.
gate_quick() { lint_fast && cargo clippy --workspace --all-targets --locked -- -D warnings; }

# The code a second system has to pass again (`just release`): anything else is covered by this
# machine's gate, and the slow lane runs the whole gate on the build host.
OS_CODE_PATHS="Cargo.toml */Cargo.toml Cargo.lock .cargo/* rust-toolchain.toml Dockerfile scripts/dev/*"
OS_CODE_MARKER='target_(os|family|env|vendor|arch)|cfg(_attr)?\(.*(unix|windows)|std::os::|libc::'

# The slow lane (`just test-slow`, after a change lands): every leg runs and is reported. What a
# leg finds is fixed forward.
SLOW_LEGS="gate kani mutants fuzz lean"
slow_leg() { "slow_$1"; }
slow_gate() { cargo xtask ci; }
slow_kani() { cargo xtask kani; }
# Five minutes on the input parser: the long random run.
slow_fuzz() { (cd fuzz && cargo +nightly fuzz run parse_command -- -max_total_time=300); }
slow_lean() {
    (cd verification/lean-model && lake build && ../check-axioms.sh AxiomCheck.lean) &&
        verification/spec-mutants.sh &&
        cargo nextest run -p domain --run-ignored only lean_oracle
}

# slow_mutants: mutation testing of what changed since the last passing slow run (SLOW_BASE), of
# everything when there is none. The Postgres crates need a database (DATABASE_URL).
slow_mutants() {
    local args=() tests=()
    if [ -n "${SLOW_BASE:-}" ]; then
        mkdir -p target
        git diff "$SLOW_BASE" HEAD >target/slow.diff
        [ -s target/slow.diff ] || { say "nothing changed since the last passing run"; return 0; }
        args=(--in-diff target/slow.diff)
    fi
    if [ -n "${DATABASE_URL:-}" ]; then
        tests=(--run-ignored all -E 'not test(/^lean_oracle::/)' --test-threads 1)
    else
        say "no DATABASE_URL: the store-pg and http-api crates are not mutated here"
        args+=(--exclude 'crates/store-pg/**' --exclude 'crates/http-api/**')
    fi
    SQLX_OFFLINE=true cargo mutants --workspace ${args[@]+"${args[@]}"} --test-tool nextest \
        --timeout 120 --no-shuffle -- ${tests[@]+"${tests[@]}"}
}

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

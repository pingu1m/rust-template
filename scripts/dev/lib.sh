# shellcheck shell=bash
# Shared by every scripts/dev command (docs/dev-flow.md): the project's name, the exit codes, the
# host profile and the folders a deploy writes. Each command sets CMD (how the user called it) and
# sources this file. The commands are the same in every project made from Felipe's templates; what
# differs per project (the gate, the build, how a role starts) is in scripts/dev/project.sh.
set -euo pipefail

# A non-interactive ssh shell (`just release` on a fleet host) may lack the usual tool folders
# (gitleaks in /opt/homebrew/bin on a Mac): append them, last, so nothing already found is shadowed.
PATH="$PATH:/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$HOME/.local/bin"

: "${PROJECT:?run this through just: the justfile sets PROJECT}"
: "${CMD:=scripts/dev}"

ROOT=$(git rev-parse --show-toplevel)
cd "$ROOT"

# Exit codes, the same in every project (docs/dev-flow.md#exit-codes).
readonly EXIT_FAIL=1 EXIT_USAGE=2 EXIT_CONFIG=10 EXIT_UNTESTED=11 EXIT_MAIN_MOVED=12 EXIT_ROLLED_BACK=13 \
    EXIT_PARTIAL_FLEET=14

# kit_paths: the machine's folders for this project. Set before project.sh loads (it may read them)
# and again after, unless project.sh set them itself: so DEV_FLOW_DATA_HOME or XDG_* set there count.
kit_paths() {
    CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/$PROJECT"
    HOST_TOML="$CONFIG_DIR/host.toml"
    FLEET="$CONFIG_DIR/fleet"
    # Releases, backups, receipts, logs and the service state of this machine: never in the checkout.
    DATA_HOME="${DEV_FLOW_DATA_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/$PROJECT}"
}
kit_paths
# The stamp is per worktree (its own git dir): one line, `SHA TREE GATE-VERSION OS`.
# stamp_file: <git dir>/<project>-tested of the worktree we are in, never the shared common dir.
stamp_file() { printf '%s/%s-tested\n' "$(git rev-parse --path-format=absolute --git-dir)" "$PROJECT"; }
GIT_DIR_ABS=$(git rev-parse --path-format=absolute --git-dir)
STAMP=$(stamp_file)

say() { printf '%s: %s\n' "$CMD" "$*" >&2; }
die() {
    local code=$1
    shift
    say "$*"
    exit "$code"
}

# DEV_FLOW_KIT_ONLY=1 (the selftest's subprocesses): the kit's defaults, without project.sh.
# shellcheck source=scripts/dev/project.sh
kit_defaults="$CONFIG_DIR|$HOST_TOML|$FLEET|$DATA_HOME"
[ -n "${DEV_FLOW_KIT_ONLY:-}" ] || . "$ROOT/scripts/dev/project.sh"
[ "$CONFIG_DIR|$HOST_TOML|$FLEET|$DATA_HOME" != "$kit_defaults" ] || kit_paths

# The project's delivery answer: prototype (main moves only through `just release`) or gated (main
# moves through pull requests and CI; `just release` tags and deploys the merged main). The
# template itself, and a project made before the question existed, is gated.
# project.sh may set DELIVERY or define its own delivery (a project Copier did not generate).
kit_delivery() {
    local answer=${DELIVERY:-}
    if [ -z "$answer" ] && [ -f .copier-answers.yml ]; then
        answer=$(awk '$1 == "delivery:" { print $2; exit }' .copier-answers.yml)
    fi
    printf '%s\n' "${answer:-gated}"
}
command -v delivery >/dev/null 2>&1 || delivery() { kit_delivery; }

# release_remotes: the remotes `just release` pushes main and the tag to, in order:
# `git config <project>.releaseRemotes` (space-separated), else every remote of this clone.
release_remotes() {
    local configured
    configured=$(git config --get "$PROJECT.releaseRemotes" || true)
    if [ -n "$configured" ]; then
        printf '%s\n' "$configured"
    else
        git remote | tr '\n' ' ' | sed 's/ $//'
    fi
}

# dirty_files:the tracked changes and untracked files `git status` shows (ignored files excluded).
dirty_files() { git status --porcelain --untracked-files=all; }

require_clean() {
    local dirty
    dirty=$(dirty_files)
    [ -z "$dirty" ] || die "$EXIT_UNTESTED" "the tree is not clean (commit or remove these first):
$dirty"
}

# toml_get FILE SECTION KEY: KEY's value in [SECTION] ("" is the top level) of a flat TOML file:
# a string without its quotes, an array as space-separated words, a number or a boolean as written.
toml_get() {
    [ -f "$1" ] || return 0
    awk -v want_section="$2" -v want_key="$3" '
        /^[[:space:]]*(#|$)/ { next }
        /^[[:space:]]*\[/ {
            section = $0
            gsub(/^[[:space:]]*\[|\][[:space:]]*(#.*)?$/, "", section)
            next
        }
        section == want_section {
            eq = index($0, "=")
            if (!eq) next
            key = substr($0, 1, eq - 1)
            gsub(/[[:space:]]/, "", key)
            if (key != want_key) next
            value = substr($0, eq + 1)
            sub(/^[[:space:]]+/, "", value)
            first = substr(value, 1, 1)
            if (first == "\"") {
                value = substr(value, 2)
                value = substr(value, 1, index(value, "\"") - 1)
            } else if (first == "[") {
                value = substr(value, 2)
                value = substr(value, 1, index(value, "]") - 1)
                gsub(/[",]/, " ", value)
                gsub(/[[:space:]]+/, " ", value)
                sub(/^ /, "", value)
                sub(/ $/, "", value)
            } else {
                sub(/[[:space:]#].*$/, "", value)
            }
            print value
            exit
        }
    ' "$1"
}

# require_deploy_tools: exit 10, before anything changes, naming every tool a deploy or rollback
# on this machine lacks: the kit's own and project.sh's DEPLOY_TOOLS (say sqlite3 for its
# backup_check), so a missing tool is not mistaken for a backup that does not open.
require_deploy_tools() {
    local tool missing=""
    for tool in git tar curl ${DEPLOY_TOOLS:-}; do
        command -v "$tool" >/dev/null 2>&1 || missing="$missing $tool"
    done
    [ -z "$missing" ] || die "$EXIT_CONFIG" "missing tools:$missing (install them, then try again; nothing changed)"
}

require_host() {
    [ -f "$HOST_TOML" ] || die "$EXIT_CONFIG" "no host profile at $HOST_TOML: run \`just host init\` first"
}

host_get() { toml_get "$HOST_TOML" "$1" "$2"; }

# HOST_PROFILE_SCHEMA: the host profile layout `just host init` writes; deploy and rollback refuse
# an older one, so a host never deploys on a profile an app's own scripts wrote before the kit.
HOST_PROFILE_SCHEMA=1

# host_profile_schema: the profile's profile_schema; a profile 1.0.0's host init wrote (it names
# the machine-wide gate setting) is 1; any other profile without the line is 0.
host_profile_schema() {
    local schema
    schema=$(host_get "" profile_schema)
    if [ -z "$schema" ] && grep -q 'written by just host init' "$HOST_TOML" 2>/dev/null \
        && grep -q 'gate_slots and light_gate_slots: set them once per machine' "$HOST_TOML" 2>/dev/null; then
        schema=1
    fi
    printf '%s\n' "${schema:-0}"
}

# require_current_profile: exit 10 when this host's profile is older than HOST_PROFILE_SCHEMA.
require_current_profile() {
    require_host
    local schema
    schema=$(host_profile_schema)
    [ "$schema" -ge "$HOST_PROFILE_SCHEMA" ] 2>/dev/null \
        || die "$EXIT_CONFIG" "$HOST_TOML is a host profile of schema $schema, older than this dev flow's $HOST_PROFILE_SCHEMA (another tool wrote it or it was written by hand): if it has host init's layout (project, roles, a [role] table with its runtime), add the line \`profile_schema = $HOST_PROFILE_SCHEMA\` at its top level, before the first table (just host init --check --fix does it); else rewrite it with just host init --force and its --role, --runtime and --port. Then deploy again"
}

# roles_here [ROLE]: the roles to act on: ROLE if this host runs it, else every role it runs.
roles_here() {
    local roles
    roles=$(host_get "" roles)
    [ -n "$roles" ] || [ -n "$ROLES_AVAILABLE" ] || die "$EXIT_USAGE" "$PROJECT has no roles: nothing runs, so there is nothing to deploy, show or roll back"
    [ -n "$roles" ] || die "$EXIT_CONFIG" "$HOST_TOML lists no roles: run \`just host init\` again"
    if [ -z "${1:-}" ]; then
        printf '%s\n' "$roles"
        return
    fi
    case " $roles " in
        *" $1 "*) printf '%s\n' "$1" ;;
        *) die "$EXIT_USAGE" "this host does not run '$1' (its roles: $roles)" ;;
    esac
}

# declared_version: the X.Y.Z the project declares, if any: project.sh's project_version, else
# Cargo.toml ([workspace.package], then [package]), pyproject.toml ([project]) or package.json.
declared_version() {
    local version=""
    if command -v project_version >/dev/null 2>&1; then
        version=$(project_version)
    elif [ -f Cargo.toml ]; then
        version=$(toml_get Cargo.toml workspace.package version)
        [ -n "$version" ] || version=$(toml_get Cargo.toml package version)
    elif [ -f pyproject.toml ]; then
        version=$(toml_get pyproject.toml project version)
    elif [ -f package.json ]; then
        version=$(sed -n 's/^  "version": *"\([^"]*\)".*/\1/p' package.json | head -n 1)
    fi
    printf '%s\n' "$version" | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' || true
}

# next_tag: the next patch version after the highest vX.Y.Z tag (v0.0.1 when there is none), or
# the declared version (declared_version) when it is ahead of that tag: a bumped version leads.
next_tag() {
    local declared
    declared=$(declared_version)
    git tag -l 'v[0-9]*' | awk -F. -v declared="$declared" '
        function newer(a, b, c) { return !seen || a > M || (a == M && (b > m || (b == m && c > p))) }
        /^v[0-9]+\.[0-9]+\.[0-9]+$/ {
            major = substr($1, 2) + 0; minor = $2 + 0; patch = $3 + 0
            if (newer(major, minor, patch)) { M = major; m = minor; p = patch; seen = 1 }
        }
        END {
            if (declared != "") {
                split(declared, d, ".")
                if (newer(d[1] + 0, d[2] + 0, d[3] + 0)) { printf "v%d.%d.%d\n", d[1], d[2], d[3]; exit }
            }
            if (seen) printf "v%d.%d.%d\n", M, m, p + 1; else print "v0.0.1"
        }'
}

# head_tag: the vX.Y.Z tag on HEAD, if any.
head_tag() { git tag --points-at HEAD -l 'v[0-9]*' | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -t. -k3,3n | tail -n 1 || true; }

now_utc() { date -u +%Y%m%dT%H%M%SZ; }

# run_with_timeout SECONDS COMMAND...: the command's status, or 124 once SECONDS have passed.
run_with_timeout() {
    local seconds=$1
    shift
    "$@" &
    local child=$! waited=0
    while kill -0 "$child" 2>/dev/null; do
        if [ "$waited" -ge "$seconds" ]; then
            kill -TERM "$child" 2>/dev/null || true
            sleep 2
            kill -KILL "$child" 2>/dev/null || true
            wait "$child" 2>/dev/null || true
            return 124
        fi
        sleep 1
        waited=$((waited + 1))
    done
    wait "$child"
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

json_string() {
    local text=${1//\\/\\\\}
    text=${text//\"/\\\"}
    printf '"%s"' "$text"
}

# gate_version [REV]: what ran the gate: the tree id of scripts/dev (the kit and project.sh) at REV.
gate_version() { git rev-parse "${1:-HEAD}:scripts/dev"; }

# stamp_line [REV]: `SHA TREE GATE-VERSION OS`, what `just test` and `just test-slow --attest` write.
stamp_line() {
    local rev=${1:-HEAD}
    printf '%s %s %s %s\n' "$(git rev-parse "$rev^{commit}")" "$(git rev-parse "$rev^{tree}")" \
        "$(gate_version "$rev")" "$(uname -s)"
}

# gate_budget: print the gate's budget in seconds, GATE_BUDGET_S (default 600). Anything but a
# positive whole number of seconds is refused (exit 2), so `just test` checks it before the run.
gate_budget() {
    local budget=${GATE_BUDGET_S-600}
    case "$budget" in
        '' | *[!0-9]* | 0*) die "$EXIT_USAGE" "GATE_BUDGET_S must be a positive whole number of seconds, not '$budget'" ;;
    esac
    printf '%s\n' "$budget"
}

# stamped_sha: the commit the stamp names ("" when there is none).
stamped_sha() { awk 'NR == 1 { print $1 }' "$STAMP" 2>/dev/null || true; }

# attest_file OS: where `just test-slow --attest` records a passing slow lane on OS for a commit.
attest_file() { printf '%s/%s-attest-%s\n' "$GIT_DIR_ABS" "$PROJECT" "$1"; }

# load_average: the machine's 1, 5 and 15 minute load; machine_cores: what it is measured against.
load_average() { uptime | sed -e 's/.*load average[s]*: *//' -e 's/,/ /g' | awk '{ print $1, $2, $3 }'; }
machine_cores() { getconf _NPROCESSORS_ONLN; }

# os_code_changed FROM TO: whether the change from FROM to TO touches code for one system, so that
# another OS has to pass again. project.sh says what that code is: OS_CODE_PATHS (path patterns,
# `*` reaching into folders) and OS_CODE_MARKER (an ERE; a changed file that holds it, before or
# after). A project that names neither, or a commit that can't be read, counts as changed.
os_code_changed() {
    [ -n "${OS_CODE_PATHS:-}${OS_CODE_MARKER:-}" ] || return 0
    local changed file pattern rev patterns
    changed=$(git diff --name-only --no-renames "$1" "$2" 2>/dev/null) || return 0
    read -ra patterns <<<"${OS_CODE_PATHS:-}"
    while IFS= read -r file; do
        [ -n "$file" ] || continue
        for pattern in ${patterns[@]+"${patterns[@]}"}; do
            # shellcheck disable=SC2254 # pattern is a glob on purpose
            case "$file" in $pattern) return 0 ;; esac
        done
        [ -n "${OS_CODE_MARKER:-}" ] || continue
        for rev in "$1" "$2"; do
            # Not grep -q: an early exit would break the pipe, and pipefail would hide the match.
            if git show "$rev:$file" 2>/dev/null | grep -E "$OS_CODE_MARKER" >/dev/null; then return 0; fi
        done
    done <<<"$changed"
    return 1
}

# rebased_only OLD NEW BASE: whether NEW is OLD's change replayed on a later BASE that touched none
# of its files: both sides of every changed file are the same blobs. A commit added, a change edited
# or a conflict resolved is a new change.
rebased_only() {
    local old_base new_base change
    [ "$1" != "$2" ] && git cat-file -e "$1^{commit}" 2>/dev/null || return 1
    old_base=$(git merge-base "$1" "$3") && new_base=$(git merge-base "$2" "$3") || return 1
    [ "$old_base" != "$new_base" ] && git merge-base --is-ancestor "$old_base" "$new_base" || return 1
    change=$(git diff --raw --no-renames --no-abbrev "$old_base" "$1")
    [ -n "$change" ] && [ "$change" = "$(git diff --raw --no-renames --no-abbrev "$new_base" "$2")" ]
}

# with_postgres VAR COMMAND...: COMMAND with a database URL in VAR: the one already there, else a
# throwaway Postgres container (DEV_FLOW_POSTGRES_IMAGE) on a port Docker picks, removed after.
# Exit 10 without either.
with_postgres() {
    local var=$1 id port tries=0
    shift
    if [ -n "${!var:-}" ]; then
        "$@"
        return
    fi
    id=$(docker run -d --rm -e POSTGRES_HOST_AUTH_METHOD=trust -p 127.0.0.1:0:5432 \
        "${DEV_FLOW_POSTGRES_IMAGE:-postgres:17-alpine}") \
        || { say "needs a Postgres: set $var, or run Docker"; return "$EXIT_CONFIG"; }
    (
        trap 'docker rm -f "$id" >/dev/null 2>&1' EXIT
        port=$(docker port "$id" 5432/tcp | head -n 1 | sed 's/.*://')
        # Over TCP: the server the image runs while it initialises listens on a socket only.
        until docker exec "$id" pg_isready -q -h 127.0.0.1 -U postgres; do
            tries=$((tries + 1))
            [ "$tries" -lt 300 ] || die "$EXIT_CONFIG" "the Postgres container was not ready in 60 s"
            sleep 0.2
        done
        export "$var=postgres://postgres@127.0.0.1:$port/postgres"
        "$@"
    )
}

# run_slow_lane: every leg in SLOW_LEGS (project.sh: slow_leg NAME), each run to its end and each
# reported; failed_legs names the ones that failed. A project without SLOW_LEGS has one leg, its
# slow(). Call it on its own line: in an `if`, `&&` or `||` bash would ignore a leg's set -e.
run_slow_lane() {
    local leg started code report=""
    failed_legs=""
    for leg in ${SLOW_LEGS:-all}; do
        say "slow lane leg: $leg"
        started=$(date +%s)
        set +e
        if [ -n "${SLOW_LEGS:-}" ]; then (set -e; slow_leg "$leg"); else (set -e; slow); fi
        code=$?
        set -e
        if [ "$code" -eq 0 ]; then
            report="$report  $leg: pass ($(($(date +%s) - started)) s)\n"
        else
            report="$report  $leg: FAIL ($(($(date +%s) - started)) s)\n"
            failed_legs="$failed_legs $leg"
        fi
    done
    say "slow lane legs:"
    printf '%b' "$report" >&2
}

# slow_log: one line per slow-lane run from any worktree of this clone: `SHA UTC pass|FAIL HOST`.
slow_log() { printf '%s/%s-slow\n' "$(git rev-parse --path-format=absolute --git-common-dir)" "$PROJECT"; }
slow_record() { printf '%s %s %s %s\n' "$1" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$2" "$3" >>"$(slow_log)"; }

# slow_base: the newest commit behind HEAD that passed the slow lane ("" when none did): where a leg
# that looks only at what changed starts from.
slow_base() {
    local sha
    [ -f "$(slow_log)" ] || return 0
    for sha in $(awk '$3 == "pass" { sha[++n] = $1 } END { while (n) print sha[n--] }' "$(slow_log)"); do
        if git merge-base --is-ancestor "$sha" HEAD 2>/dev/null; then
            printf '%s\n' "$sha"
            return 0
        fi
    done
}

# slow_status: how the last slow-lane run ended, and how far HEAD has moved since.
slow_status() {
    local sha at result host
    [ -s "$(slow_log)" ] || { echo "slow lane: never run here: just test-slow"; return 0; }
    read -r sha at result host <<<"$(tail -n 1 "$(slow_log)")"
    printf 'slow lane: %s at %s on %s (%s), %s commit(s) ago\n' "$result" \
        "$(git rev-parse --short "$sha" 2>/dev/null || echo "$sha")" "$host" "$at" \
        "$(git rev-list --count "$sha..HEAD" 2>/dev/null || echo '?')"
}

# slow_tree LANE: the folder under ~/ci on the build host that holds this checkout's tree and its
# build output. A linked worktree has its own, and so does the slow lane (its legs change sources
# and may run while a gate does): no build folder ever serves two different trees.
slow_tree() {
    local name=$PROJECT
    [ "$GIT_DIR_ABS" = "$(git rev-parse --path-format=absolute --git-common-dir)" ] \
        || name="$name-$(basename "$GIT_DIR_ABS")"
    [ "$1" = gate ] || name="$name-slow"
    printf '%s\n' "$name"
}

# host_setting KEY DEFAULT: a top-level setting of the host profile, or DEFAULT without one.
host_setting() {
    local value
    value=$(toml_get "$HOST_TOML" "" "$1")
    printf '%s\n' "${value:-$2}"
}

# require_disk PATH: exit 10 when the filesystem holding PATH has less free space than the host
# profile's min_free_gb (default 2): a full disk is a cause outside the repo, not a test failure.
require_disk() {
    local path=$1 floor free_kb
    floor=$(host_setting min_free_gb 2)
    while [ ! -e "$path" ]; do path=$(dirname "$path"); done
    free_kb=$(df -Pk "$path" | awk 'NR == 2 { print $4 }')
    [ "$free_kb" -ge $((floor * 1024 * 1024)) ] \
        || die "$EXIT_CONFIG" "$((free_kb / 1024 / 1024)) GB free on the disk of $path, under the floor of $floor GB (min_free_gb in $HOST_TOML): free space first"
}

# machine_setting KEY DEFAULT: a machine-wide setting (~/.config/dev-flow/host.toml), else DEFAULT.
machine_setting() {
    local value
    value=$(toml_get "$(machine_toml)" "" "$1")
    printf '%s\n' "${value:-$2}"
}

# The build caches inside an attest tree: what the sweep may delete. Sources are never in them.
ATTEST_BUILD_DIRS="target node_modules/.cache .pytest_cache .mypy_cache .ruff_cache .turbo .next/cache"

# attest_disk_floor CI_ROOT: on the build host, exit 10 when its disk has less than
# attest_min_free_gb (machine-wide, default 20) free, naming the biggest trees under CI_ROOT.
attest_disk_floor() {
    local root=$1 floor free_kb
    floor=$(machine_setting attest_min_free_gb 20)
    mkdir -p "$root"
    free_kb=$(df -Pk "$root" | awk 'NR == 2 { print $4 }')
    [ "$free_kb" -lt $((floor * 1024 * 1024)) ] || return 0
    die "$EXIT_CONFIG" "$((free_kb / 1024 / 1024)) GB free on $(hostname)'s disk of $root, under the attest floor of $floor GB (attest_min_free_gb in $(machine_toml)): clean the biggest trees first:
$(du -sk "$root"/* 2>/dev/null | sort -rn | head -n 5 | awk '{ printf "  %6.1f GB  %s\n", $1 / 1048576, $2 }')"
}

# attest_sweep DIR: after a green attest, keep DIR's build caches bounded: project.sh's
# cache_sweep DIR DAYS when defined, else delete files in ATTEST_BUILD_DIRS not modified in
# cache_days (machine-wide, default 7); then, when DIR is still over attest_max_gb (default 20),
# remove those build dirs (the next run builds from scratch).
attest_sweep() {
    local dir=$1 days max size_kb build
    days=$(machine_setting cache_days 7)
    max=$(machine_setting attest_max_gb 20)
    if command -v cache_sweep >/dev/null 2>&1; then
        cache_sweep "$dir" "$days"
    else
        for build in $ATTEST_BUILD_DIRS; do
            [ -d "$dir/$build" ] || continue
            find "$dir/$build" -type f -mtime +"$days" -delete 2>/dev/null || true
            find "$dir/$build" -mindepth 1 -type d -empty -delete 2>/dev/null || true
        done
    fi
    size_kb=$(du -sk "$dir" | awk '{ print $1 }')
    if [ "$size_kb" -gt $((max * 1024 * 1024)) ]; then
        for build in $ATTEST_BUILD_DIRS; do rm -rf "${dir:?}/$build"; done
        say "$dir was $((size_kb / 1024 / 1024)) GB, over attest_max_gb $max: removed its build caches"
    fi
    say "$dir: $(du -sh "$dir" | awk '{ print $1 }') after the sweep (cache_days $days)"
}

# The gate slots every project on this machine shares, per weight: heavy (the default) or light
# (GATE_WEIGHT=light in project.sh, or DEV_FLOW_GATE_WEIGHT=light for a toy or proof run).
gate_dir() { printf '%s/dev-flow/gate-slots%s\n' "${XDG_STATE_HOME:-$HOME/.local/state}" "$([ "$1" = light ] && echo /light || true)"; }

# gate_weight: heavy or light, what this run's gate costs the machine.
gate_weight() {
    case "${DEV_FLOW_GATE_WEIGHT:-${GATE_WEIGHT:-heavy}}" in
        light) echo light ;;
        *) echo heavy ;;
    esac
}

# GATE_POLL_S: seconds between two looks at the queue; short, so a freed slot does not sit idle.
GATE_POLL_S=${GATE_POLL_S:-2}

# gate_lock DIR / gate_unlock DIR: a mkdir lock around the queue's counter (macOS has no flock).
# A lock still there after 30 s of trying belongs to a writer that died holding it: it is broken.
gate_lock() {
    local tries=0
    until mkdir "$1/lock" 2>/dev/null; do
        tries=$((tries + 1))
        if [ "$tries" -ge 300 ]; then
            rm -rf "$1/lock"
            tries=0
        fi
        sleep 0.1
    done
}
gate_unlock() { rm -rf "$1/lock"; }

# gate_prune DIR: drop the tickets and slots whose process is gone.
gate_prune() {
    local entry pid
    for entry in "$1"/queue/* "$1"/[0-9]*/holder; do
        [ -f "$entry" ] || continue
        pid=$(awk '{ print $1; exit }' "$entry" 2>/dev/null || true)
        [ -z "$pid" ] || kill -0 "$pid" 2>/dev/null && continue
        case "$entry" in
            */holder) rm -rf "$(dirname "$entry")" ;;
            *) rm -f "$entry" ;;
        esac
    done
}

# gate_holders WEIGHT: one line per slot held: `PROJECT since TIME (pid N)`.
gate_holders() {
    local holder
    for holder in "$(gate_dir "$1")"/[0-9]*/holder; do
        [ -f "$holder" ] || continue
        awk '{ printf "%s since %s (pid %s)\n", $2, $4, $1 }' "$holder"
    done
}

# machine_toml: the settings every project on this machine shares, read before a project's own
# host profile: the gate slots, since every project shares one slot folder.
machine_toml() { printf '%s/dev-flow/host.toml\n' "${XDG_CONFIG_HOME:-$HOME/.config}"; }

# GATE_MEMORY_GB: the memory one heavy gate (a full build and test run) takes, roughly (project.sh may set it).
GATE_MEMORY_GB=${GATE_MEMORY_GB:-8}

# machine_gate_slots: heavy gates this machine runs at once by default: a quarter of its cores,
# no more than its memory holds at GATE_MEMORY_GB each, at least 1.
machine_gate_slots() {
    local cores mem_gb by_cores by_memory
    cores=$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)
    if [ -r /proc/meminfo ]; then
        mem_gb=$(awk '/^MemTotal:/ { print int($2 / 1048576) }' /proc/meminfo)
    else
        mem_gb=$(($(sysctl -n hw.memsize 2>/dev/null || echo 8589934592) / 1073741824))
    fi
    by_cores=$((cores / 4))
    by_memory=$((mem_gb / GATE_MEMORY_GB))
    [ "$by_memory" -ge "$by_cores" ] || by_cores=$by_memory
    [ "$by_cores" -ge 1 ] || by_cores=1
    echo "$by_cores"
}

# gate_slot_count WEIGHT: the gates of WEIGHT this machine runs at once: gate_slots (light:
# light_gate_slots) in machine_toml, else in the project's host profile, else machine_gate_slots
# (light: 2). Read on every look at the queue, so raising it frees runs already waiting.
gate_slot_count() {
    local key=gate_slots value
    [ "$1" != light ] || key=light_gate_slots
    value=$(toml_get "$(machine_toml)" "" "$key")
    [ -n "$value" ] || value=$(toml_get "$HOST_TOML" "" "$key")
    if [ -z "$value" ]; then
        if [ "$1" = light ]; then value=2; else value=$(machine_gate_slots); fi
    fi
    echo "$value"
}

# gate_slot_take: wait for one of this machine's gate slots of this run's weight (gate_slot_count),
# shared by every project on the machine.
# Waiters are served first come, first served: each takes a numbered ticket and may take a free
# slot only when fewer tickets are ahead of it than slots are free. DEV_FLOW_GATE_PRIORITY=high puts
# a ticket ahead of the normal ones (first come, first served among highs). A slot or ticket whose process
# is gone is dropped. gate_slot_drop gives the slot back.
GATE_SLOT=""
gate_slot_take() {
    local weight dir slots number ticket ahead free n polls=0
    weight=$(gate_weight)
    dir=$(gate_dir "$weight")
    mkdir -p "$dir/queue"
    gate_lock "$dir"
    number=$(($(cat "$dir/counter" 2>/dev/null || echo 0) + 1))
    printf '%s\n' "$number" >"$dir/counter"
    # A high-priority ticket (DEV_FLOW_GATE_PRIORITY=high: a P0 release) sorts before every normal
    # one and after earlier highs; it never takes a slot from a running gate.
    ticket="$dir/queue/$([ "${DEV_FLOW_GATE_PRIORITY:-normal}" = high ] && echo 0 || echo 1)-$(printf '%012d' "$number")"
    printf '%s %s %s %s\n' "$$" "$PROJECT" "$ROOT" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$ticket"
    gate_unlock "$dir"
    while :; do
        slots=$(gate_slot_count "$weight")
        gate_prune "$dir"
        ahead=$(find "$dir/queue" -type f ! -name "$(basename "$ticket")" | awk -F/ -v me="$(basename "$ticket")" '$NF < me' | wc -l | tr -d ' ')
        free=0
        for n in $(seq 1 "$slots"); do [ -d "$dir/$n" ] || free=$((free + 1)); done
        if [ "$ahead" -lt "$free" ]; then
            for n in $(seq 1 "$slots"); do
                if mkdir "$dir/$n" 2>/dev/null; then
                    printf '%s %s %s %s\n' "$$" "$PROJECT" "$ROOT" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$dir/$n/holder"
                    rm -f "$ticket"
                    GATE_SLOT="$dir/$n"
                    return 0
                fi
            done
        fi
        if [ $((polls % 30)) -eq 0 ]; then
            say "waiting for a $weight gate slot ($slots on this machine, $ahead ahead of us): held by $(gate_holders "$weight" | paste -sd, -)"
        fi
        sleep "$GATE_POLL_S"
        polls=$((polls + 1))
    done
}
gate_slot_drop() { [ -z "$GATE_SLOT" ] || rm -rf "$GATE_SLOT"; }

# project_lock KIND: one release, deploy or rollback of this project at a time on this machine,
# from any checkout: a lock folder under the state dir, keyed by project. Held: exit 10 naming the
# holder. A holder that is gone is taken over; a command the holder runs (release runs deploy)
# goes on; the lock goes away when this process exits.
project_lock() {
    local dir holder pid
    [ -z "${DEV_FLOW_PROJECT_LOCK:-}" ] || return 0
    dir="${XDG_STATE_HOME:-$HOME/.local/state}/dev-flow/locks/$PROJECT"
    mkdir -p "$(dirname "$dir")"
    if ! mkdir "$dir" 2>/dev/null; then
        local tries=0
        # A holder writes its line just after its mkdir: give it two seconds before calling it gone.
        until [ -s "$dir/holder" ] || [ "$tries" -ge 20 ]; do sleep 0.1; tries=$((tries + 1)); done
        holder=$(cat "$dir/holder" 2>/dev/null || true)
        pid=${holder%% *}
        if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
            die "$EXIT_CONFIG" "another $(printf '%s' "$holder" | awk '{ print $2 " of " $3 " since " $4 }') (pid $pid) holds $PROJECT on this machine: wait for it, then try again"
        fi
        rm -rf "$dir"
        mkdir "$dir" || die "$EXIT_CONFIG" "cannot take the $PROJECT lock at $dir"
    fi
    printf '%s %s %s %s\n' "$$" "$1" "$ROOT" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$dir/holder"
    export DEV_FLOW_PROJECT_LOCK=$$
    # shellcheck disable=SC2064 # the folder is fixed now, on purpose
    trap "rm -rf '$dir'" EXIT
}

# gitleaks_config_args: `--config <repo>/.gitleaks.toml` when the repo has one (its allowlist), else
# nothing. A scan of a file outside the repo (a log) does not find that config by itself.
gitleaks_config_args() { [ ! -f "$ROOT/.gitleaks.toml" ] || printf -- '--config %s\n' "$ROOT/.gitleaks.toml"; }

# remote_sh HOST SCRIPT: SCRIPT on HOST over ssh in a login shell (`bash -lc`), so the tools a
# login sets on PATH (just, cargo, Homebrew) are found; SCRIPT is quoted once, here.
remote_sh() {
    local host=$1
    shift
    ssh -o BatchMode=yes "$host" "bash -lc $(printf '%q' "$*")"
}

# logged KIND "$@": re-runs the calling command with its stderr also kept in
# <data>/logs/KIND-<time>.log (mode 0600), then scans that log with gitleaks. A secret in the log
# fails the step (exit 1) and the log stays, readable by its owner only. Call it first thing.
logged() {
    local kind=$1 log code=0
    shift
    if [ -n "${DEV_FLOW_LOGGED:-}" ]; then
        unset DEV_FLOW_LOGGED # the commands this one runs keep their own logs
        return 0
    fi
    mkdir -p "$DATA_HOME/logs"
    log="$DATA_HOME/logs/$kind-$(now_utc).log"
    (umask 077 && : >"$log")
    set +e
    { DEV_FLOW_LOGGED=1 "$0" "$@" 2>&1 1>&3 3>&- | tee -a "$log" >&2; } 3>&1
    code=${PIPESTATUS[0]}
    set -e
    # shellcheck disable=SC2046 # gitleaks_config_args is no words or two
    if ! gitleaks dir "$log" $(gitleaks_config_args) --redact --no-banner --exit-code 1 >/dev/null 2>&1; then
        say "gitleaks found a secret in $log: the step fails; the log is kept, readable by you only"
        exit "$EXIT_FAIL"
    fi
    exit "$code"
}

# with_keys ROLE COMMAND...: COMMAND with the role's cofre keys in its environment (names in the host
# profile, values from `cofre run`, never on a command line), or plain when the role names none.
with_keys() {
    local keys
    keys=$(host_get "$1" cofre_keys | tr ' ' ',')
    shift
    if [ -n "$keys" ]; then
        cofre run --scope personal --only "$keys" -- "$@"
    else
        "$@"
    fi
}

# cofre_reachable ROLE: when the role names cofre keys, check that cofre hands them out (three
# tries, 20 s each). A secret store that does not answer is exit 10, before anything changes.
cofre_reachable() {
    local keys try
    keys=$(host_get "$1" cofre_keys | tr ' ' ',')
    [ -n "$keys" ] || return 0
    for try in 1 2 3; do
        if run_with_timeout 20 cofre run --scope personal --only "$keys" -- true >/dev/null 2>&1; then
            return 0
        fi
        say "$1: cofre did not hand out $keys (try $try of 3)"
        sleep $((try * 2))
    done
    die "$EXIT_CONFIG" "$1: the secret store did not answer: nothing changed; try again when cofre is up"
}

# project.sh may name it instead: release_schema_of DIR (a numeric id).
# schema_of DIR: the schema a source tree carries: the id of the newest file in its MIGRATIONS_DIR
# ("" when it has none). Ids compare as numbers (schema_older A B).
schema_of() {
    local dir="$1/${MIGRATIONS_DIR:-migrations}" newest
    if command -v release_schema_of >/dev/null 2>&1; then release_schema_of "$1"; return; fi
    [ -d "$dir" ] || return 0
    newest=$(find "$dir" -maxdepth 1 -type f -name '*.sql' | LC_ALL=C sort | tail -n 1)
    [ -z "$newest" ] || basename "$newest" | sed 's/_.*//'
}

# schema_older A B: whether schema A is older than schema B ("" is older than any).
schema_older() {
    [ -n "$2" ] || return 1
    [ -z "$1" ] || [ "$((10#$1))" -lt "$((10#$2))" ]
}

# on_tag_json JSON TAG: whether a `just status --json` answer shows every role on TAG, running and
# healthy (a role row is the object with a runtime; receipts inside it have none).
on_tag_json() {
    local roles good
    roles=$(printf '%s' "$1" | grep -oE '"role":"[^"]*","runtime":' | wc -l | tr -d ' ')
    good=$(printf '%s' "$1" | grep -oE "\"role\":\"[^\"]*\",\"runtime\":\"[a-z]+\",\"tag\":\"$2\",\"commit\":\"[0-9a-f]+\",\"running\":true,\"health\":\"healthy\"" | wc -l | tr -d ' ')
    [ "$roles" -gt 0 ] && [ "$roles" -eq "$good" ]
}

# build_on_of REST: the builder a fleet line names after its path (`build_on=HOST`), else local.
build_on_of() {
    local word
    for word in $1; do
        case "$word" in build_on=?*) printf '%s\n' "${word#build_on=}"; return ;; esac
    done
    printf 'local\n'
}

# kit_canonical: whether this checkout is pingu1m/rust-template, where the dev flow's versions are
# made (just conform --write) and tagged dev-flow-vX.Y.Z by just release.
kit_canonical() {
    case "$(git config --get remote.origin.url 2>/dev/null || true)" in
        *pingu1m/rust-template | *pingu1m/rust-template.git) return 0 ;;
        *) return 1 ;;
    esac
}

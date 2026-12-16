# shellcheck shell=bash
# Shared by every scripts/dev command (docs/dev-flow.md): the project's name, the exit codes, the
# host profile and the folders a deploy writes. Each command sets CMD (how the user called it) and
# sources this file. The commands are the same in every project made from Felipe's templates; what
# differs per project (the gate, the build, how a role starts) is in scripts/dev/project.sh.
set -euo pipefail

: "${PROJECT:?run this through just: the justfile sets PROJECT}"
: "${CMD:=scripts/dev}"

ROOT=$(git rev-parse --show-toplevel)
cd "$ROOT"

# Exit codes, the same in every project (docs/dev-flow.md#exit-codes).
readonly EXIT_FAIL=1 EXIT_USAGE=2 EXIT_CONFIG=10 EXIT_UNTESTED=11 EXIT_MAIN_MOVED=12 EXIT_ROLLED_BACK=13

CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/$PROJECT"
HOST_TOML="$CONFIG_DIR/host.toml"
FLEET="$CONFIG_DIR/fleet"
# Releases, backups, receipts, logs and the service state of this machine: never in the checkout.
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}/$PROJECT"
STAMP="$(git rev-parse --path-format=absolute --git-common-dir)/$PROJECT-tested"

say() { printf '%s: %s\n' "$CMD" "$*" >&2; }
die() {
    local code=$1
    shift
    say "$*"
    exit "$code"
}

# shellcheck source=scripts/dev/project.sh
. "$ROOT/scripts/dev/project.sh"

# The project's delivery answer: prototype (main moves only through `just release`) or gated (main
# moves through pull requests and CI; `just release` tags and deploys the merged main). The
# template itself, and a project made before the question existed, is gated.
delivery() {
    local answer=""
    if [ -f .copier-answers.yml ]; then
        answer=$(awk '$1 == "delivery:" { print $2; exit }' .copier-answers.yml)
    fi
    printf '%s\n' "${answer:-gated}"
}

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

require_host() {
    [ -f "$HOST_TOML" ] || die "$EXIT_CONFIG" "no host profile at $HOST_TOML: run \`just host init\` first"
}

host_get() { toml_get "$HOST_TOML" "$1" "$2"; }

# roles_here [ROLE]: the roles to act on: ROLE if this host runs it, else every role it runs.
roles_here() {
    local roles
    roles=$(host_get "" roles)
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

# next_tag: the next patch version after the highest vX.Y.Z tag (v0.0.1 when there is none).
next_tag() {
    git tag -l 'v[0-9]*' | awk -F. '
        /^v[0-9]+\.[0-9]+\.[0-9]+$/ {
            major = substr($1, 2) + 0; minor = $2 + 0; patch = $3 + 0
            if (!seen || major > M || (major == M && (minor > m || (minor == m && patch > p)))) {
                M = major; m = minor; p = patch; seen = 1
            }
        }
        END { if (seen) printf "v%d.%d.%d\n", M, m, p + 1; else print "v0.0.1" }'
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

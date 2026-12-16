# shellcheck shell=bash
# How a role runs on this machine, by its host profile's `runtime` (docs/dev-flow.md#host-profile):
#   process  a background process with a pid file (no service manager; does not survive a reboot)
#   launchd  a macOS user agent, label dev.<project>.<role>
#   systemd  a Linux user unit, <project>-<role>.service
#   compose  a docker compose project, <project>-<role>, running the image the release built
#            (scripts/dev/project.sh: image_build, container_port, container_env)
# Every runtime starts `<DATA_HOME>/current-<role>/run`, so a swap of that link plus a restart
# changes the version (for compose, `run` is `docker compose up -d` of the release's compose.yaml).
# Sourced after lib.sh.

RELEASES="$DATA_HOME/releases"
STATE="$DATA_HOME/state"
LOGS="$DATA_HOME/logs"
RECEIPTS="$DATA_HOME/receipts"
BACKUPS="$DATA_HOME/backups"
# Ops scripts installed from the tag a deploy put here, and the manifest of every file a deploy
# installed on this machine outside a release folder (checksum, path, where it came from).
OPS="$DATA_HOME/ops"
HOST_FILES="$DATA_HOME/state/host-files"

runtime_of() {
    local runtime
    runtime=$(host_get "$1" runtime)
    case "$runtime" in
        process | launchd | systemd) printf '%s\n' "$runtime" ;;
        compose)
            command -v image_build >/dev/null 2>&1 \
                || die "$EXIT_CONFIG" "$PROJECT builds no container image (scripts/dev/project.sh has no image_build): pick process, launchd or systemd"
            printf '%s\n' "$runtime"
            ;;
        "") die "$EXIT_CONFIG" "$HOST_TOML: [$1] has no runtime (process, launchd, systemd or compose)" ;;
        *) die "$EXIT_CONFIG" "$HOST_TOML: [$1] runtime '$runtime' is not process, launchd, systemd or compose" ;;
    esac
}

current_link() { printf '%s/current-%s\n' "$DATA_HOME" "$1"; }
previous_link() { printf '%s/previous-%s\n' "$DATA_HOME" "$1"; }
label_of() { printf 'dev.%s.%s\n' "$PROJECT" "$1"; }
unit_of() { printf '%s-%s.service\n' "$PROJECT" "$1"; }
plist_of() { printf '%s/Library/LaunchAgents/%s.plist\n' "$HOME" "$(label_of "$1")"; }
compose_project_of() { printf '%s-%s\n' "$PROJECT" "$1"; }
log_of() { printf '%s/%s.log\n' "$LOGS" "$1"; }

# release_of LINK: the release folder a link points at ("" when there is none).
release_of() {
    if [ -L "$1" ]; then readlink "$1"; fi
}

# point LINK TARGET: re-point LINK at TARGET (a folder) without following the old link.
point() {
    ln -sfn "$2" "$1.new"
    mv -f "$1.new" "$1" 2>/dev/null || { rm -f "$1" && mv "$1.new" "$1"; }
    # BSD mv moves a link onto a link-to-folder into that folder: check and repair.
    if [ "$(readlink "$1")" != "$2" ]; then
        rm -f "$1" "$2/$(basename "$1").new"
        ln -sfn "$2" "$1"
    fi
}

# stop_role ROLE [RUNTIME]: stop the role's service; RUNTIME (default the host profile's) names
# the one a release from before a runtime switch runs on.
stop_role() {
    local role=$1 runtime pid
    runtime=${2:-$(runtime_of "$role")}
    mkdir -p "$STATE" "$LOGS"
    case "$runtime" in
        process)
            pid=$(cat "$STATE/$role.pid" 2>/dev/null || true)
            if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
                kill -TERM "$pid" 2>/dev/null || true
                local waited=0
                while kill -0 "$pid" 2>/dev/null && [ "$waited" -lt 10 ]; do
                    sleep 1
                    waited=$((waited + 1))
                done
                kill -KILL "$pid" 2>/dev/null || true
            fi
            rm -f "$STATE/$role.pid"
            ;;
        launchd) launchctl bootout "gui/$(id -u)/$(label_of "$role")" 2>/dev/null || true ;;
        systemd) systemctl --user stop "$(unit_of "$role")" 2>/dev/null || true ;;
        compose) docker compose -p "$(compose_project_of "$role")" down >>"$(log_of "$role")" 2>&1 || true ;;
    esac
}

start_role() {
    local role=$1 runtime run
    runtime=$(runtime_of "$role")
    run="$(current_link "$role")/run"
    mkdir -p "$STATE" "$LOGS"
    case "$runtime" in
        process)
            nohup "$run" >>"$(log_of "$role")" 2>&1 </dev/null &
            printf '%s\n' "$!" >"$STATE/$role.pid"
            ;;
        launchd)
            local plist
            plist=$(mktemp "${TMPDIR:-/tmp}/$PROJECT-plist.XXXXXX")
            cat >"$plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$(label_of "$role")</string>
  <key>ProgramArguments</key><array><string>$run</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>$(log_of "$role")</string>
  <key>StandardErrorPath</key><string>$(log_of "$role")</string>
</dict>
</plist>
EOF
            install_file "$plist" "$(plist_of "$role")" "generated:launchd"
            rm -f "$plist"
            launchctl bootstrap "gui/$(id -u)" "$(plist_of "$role")"
            ;;
        compose) "$run" >>"$(log_of "$role")" 2>&1 ;;
        systemd)
            local units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user" unit
            unit=$(mktemp "${TMPDIR:-/tmp}/$PROJECT-unit.XXXXXX")
            cat >"$unit" <<EOF
[Unit]
Description=$PROJECT $role (written by just deploy)

[Service]
ExecStart=$run
Restart=on-failure

[Install]
WantedBy=default.target
EOF
            install_file "$unit" "$units/$(unit_of "$role")" "generated:systemd"
            rm -f "$unit"
            systemctl --user daemon-reload
            systemctl --user enable -q "$(unit_of "$role")"
            systemctl --user restart "$(unit_of "$role")"
            ;;
    esac
}

restart_role() {
    stop_role "$1"
    start_role "$1"
}

# running ROLE: whether the role's service is up, by its runtime.
running() {
    local role=$1 pid
    case "$(runtime_of "$role")" in
        process)
            pid=$(cat "$STATE/$role.pid" 2>/dev/null || true)
            [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null
            ;;
        launchd) launchctl print "gui/$(id -u)/$(label_of "$role")" 2>/dev/null | grep -q 'state = running' ;;
        systemd) systemctl --user is-active -q "$(unit_of "$role")" ;;
        compose) [ -n "$(docker compose -p "$(compose_project_of "$role")" ps --status running -q 2>/dev/null)" ] ;;
    esac
}

# healthy ROLE COMMIT: polls the role's health_url until it answers 2xx (and, when version_url is
# set, until that body names COMMIT), for health_timeout seconds (default 30).
healthy() {
    local role=$1 commit=$2 url version_url timeout waited=0
    url=$(host_get "$role" health_url)
    version_url=$(host_get "$role" version_url)
    timeout=$(host_get "$role" health_timeout)
    timeout=${timeout:-30}
    [ -n "$url" ] || die "$EXIT_CONFIG" "$HOST_TOML: [$role] has no health_url"
    while [ "$waited" -lt "$timeout" ]; do
        if running "$role" && curl -fsS -o /dev/null --max-time 5 "$url" 2>/dev/null; then
            if [ -z "$version_url" ] || curl -fsS --max-time 5 "$version_url" 2>/dev/null | grep -q "$commit"; then
                return 0
            fi
        fi
        sleep 1
        waited=$((waited + 1))
    done
    return 1
}

# write_receipt ROLE TAG COMMIT OUTCOME [FROM]: one JSON line per deploy or rollback. The globals
# schema_before, schema_after and backup_file (set by deploy and rollback) go in too.
write_receipt() {
    mkdir -p "$RECEIPTS"
    local file
    file="$RECEIPTS/$(now_utc)-$1-$2.json"
    printf '{"project":%s,"role":%s,"tag":%s,"commit":%s,"outcome":%s,"from":%s,"schema_before":%s,"schema_after":%s,"backup":%s,"host":%s,"at":%s}\n' \
        "$(json_string "$PROJECT")" "$(json_string "$1")" "$(json_string "$2")" "$(json_string "$3")" \
        "$(json_string "$4")" "$(json_string "${5:-}")" "$(json_string "${schema_before:-}")" \
        "$(json_string "${schema_after:-}")" "$(json_string "${backup_file:-}")" "$(json_string "$(hostname)")" \
        "$(json_string "$(date -u +%Y-%m-%dT%H:%M:%SZ)")" >"$file"
    printf '%s\n' "$file"
}

# backup ROLE TAG: the role's data_dir as <data>/backups/<role>-<time>-before-<TAG>.tar.gz, with the
# schema it is at beside it (.schema); sets backup_file. A backup that does not open is exit 1.
backup() {
    local role=$1 tag=$2 data_dir
    backup_file=""
    data_dir=$(host_get "$role" data_dir)
    if [ -z "$data_dir" ] || [ ! -d "$data_dir" ]; then
        say "$role: no data_dir to back up"
        return 0
    fi
    mkdir -p "$BACKUPS"
    backup_file="$BACKUPS/$role-$(now_utc)-before-$tag.tar.gz"
    tar -czf "$backup_file" -C "$(dirname "$data_dir")" "$(basename "$data_dir")" \
        || die "$EXIT_FAIL" "$role: backup of $data_dir failed; nothing changed on this machine"
    live_schema "$role" >"$backup_file.schema"
    backup_opens "$backup_file" "$role" \
        || die "$EXIT_FAIL" "$role: the backup $backup_file does not open; nothing changed on this machine"
    say "$role: backed up $data_dir to $backup_file (it opens)"
}

# migrate ROLE FOLDER: bring the role's data to the release's schema with project.sh's
# migrate_role ROLE, run in the release folder (it reaches secrets through with_keys ROLE). A project
# without migrate_role has no schema outside the release (an in-memory store): only the record moves.
migrate() {
    local role=$1 folder=$2
    say "$role: migrate the data from schema ${schema_before:-none} to $schema_after"
    if command -v migrate_role >/dev/null 2>&1 && ! (cd "$folder" && migrate_role "$role"); then
        die "$EXIT_FAIL" "$role: the migration to $schema_after failed; the running release is unchanged, and ${backup_file:-no backup} holds the data from before"
    fi
    set_live_schema "$role" "$schema_after"
}

# live_schema ROLE: the schema this machine's data for ROLE is at ("" before the first deploy
# that knew about schemas). set_live_schema ROLE SCHEMA records a migration or a restore.
live_schema() { cat "$STATE/$1.schema" 2>/dev/null || true; }
set_live_schema() {
    mkdir -p "$STATE"
    printf '%s\n' "$2" >"$STATE/$1.schema"
}
release_schema() { cat "$1/SCHEMA" 2>/dev/null || true; }

# backup_opens FILE ROLE: the backup is a readable archive that unpacks, and the project's
# backup_check ROLE DIR (project.sh, optional: open the database, run its integrity check) passes
# on the unpacked copy.
backup_opens() {
    local check
    check=$(mktemp -d "${TMPDIR:-/tmp}/$PROJECT-backup-check.XXXXXX")
    if ! tar -xzf "$1" -C "$check" 2>/dev/null; then
        rm -rf "$check"
        return 1
    fi
    if command -v backup_check >/dev/null 2>&1 && ! backup_check "$2" "$check"; then
        rm -rf "$check"
        return 1
    fi
    rm -rf "$check"
}

# install_file SOURCE DEST ORIGIN: put SOURCE at DEST by an atomic rename, the old DEST kept as
# DEST.prev, and record its checksum and ORIGIN in the host-files manifest (`just status` shows
# drift from it).
install_file() {
    local source=$1 dest=$2 origin=$3 sum
    mkdir -p "$(dirname "$dest")" "$(dirname "$HOST_FILES")"
    sum=$(sha256_of "$source" | awk '{ print $1 }')
    if [ ! -f "$dest" ] || [ "$(sha256_of "$dest" | awk '{ print $1 }')" != "$sum" ]; then
        cp -p "$source" "$dest.new"
        [ ! -f "$dest" ] || cp -p "$dest" "$dest.prev"
        mv -f "$dest.new" "$dest"
    fi
    { awk -v dest="$dest" '$2 != dest' "$HOST_FILES" 2>/dev/null || true; printf '%s %s %s\n' "$sum" "$dest" "$origin"; } >"$HOST_FILES.new"
    mv -f "$HOST_FILES.new" "$HOST_FILES"
}

# install_ops TAG: the tag's scripts/dev into <data>/ops: the ops scripts this host runs outside a
# checkout, and what `just status` checks for drift.
install_ops() {
    local tag=$1 tree file
    tree=$(mktemp -d "${TMPDIR:-/tmp}/$PROJECT-ops.XXXXXX")
    git archive --format=tar "$tag" scripts/dev | tar -x -C "$tree"
    for file in "$tree"/scripts/dev/*; do
        install_file "$file" "$OPS/$(basename "$file")" "$tag:scripts/dev/$(basename "$file")"
    done
    rm -rf "$tree"
}

# host_file_drift [TAG]: one line per installed file that no longer matches what a deploy
# installed (`changed`, `missing`), or that came from another tag than TAG (`from vX.Y.Z`).
host_file_drift() {
    local tag=${1:-} sum dest origin
    [ -f "$HOST_FILES" ] || return 0
    while read -r sum dest origin; do
        if [ ! -f "$dest" ]; then
            printf '%s missing\n' "$dest"
        elif [ "$(sha256_of "$dest" | awk '{ print $1 }')" != "$sum" ]; then
            printf '%s changed\n' "$dest"
        elif [ -n "$tag" ] && [ "${origin%%:*}" != generated ] && [ "${origin%%:*}" != "$tag" ]; then
            printf '%s from %s\n' "$dest" "${origin%%:*}"
        fi
    done <"$HOST_FILES"
}

# prune ROLE: keep the newest keep_backups (host profile, default 5) backups and release folders
# of ROLE; the releases current and previous point at always stay.
prune() {
    local role=$1 keep current previous folder ref _id
    keep=$(host_setting keep_backups 5)
    current=$(release_of "$(current_link "$role")")
    previous=$(release_of "$(previous_link "$role")")
    # shellcheck disable=SC2012 # names are ours: <role>-<time>-before-<tag>.tar.gz
    { ls -1t "$BACKUPS/$role"-*.tar.gz 2>/dev/null || true; } | tail -n +"$((keep + 1))" | while read -r folder; do
        rm -f "$folder" "$folder.schema"
    done
    # shellcheck disable=SC2012 # names are ours: releases/<tag>/<role>
    { ls -1td "$RELEASES"/*/"$role" 2>/dev/null || true; } | tail -n +"$((keep + 1))" | while read -r folder; do
        [ "$folder" != "$current" ] && [ "$folder" != "$previous" ] || continue
        if [ -f "$folder/IMAGE" ]; then
            read -r ref _id <"$folder/IMAGE"
            docker image rm -f "$ref" >/dev/null 2>&1 || true
        fi
        rm -rf "$folder"
        rmdir "$(dirname "$folder")" 2>/dev/null || true
    done
}

# verify_release FOLDER: its files match the SHA256SUMS written when it was built.
# A compose release also names its image and the image id it was built as; that image must still
# be the same bytes (docker's id is the digest of its configuration).
verify_release() {
    [ -f "$1/SHA256SUMS" ] && (cd "$1" && sha256_of -c --quiet SHA256SUMS >/dev/null 2>&1) || return 1
    [ -f "$1/IMAGE" ] || return 0
    local ref id
    read -r ref id <"$1/IMAGE"
    [ "$(docker image inspect --format '{{.Id}}' "$ref" 2>/dev/null)" = "$id" ]
}

# compose_file ROLE IMAGE: the compose.yaml of a release: IMAGE on 127.0.0.1:<port>, the role's
# data_dir mounted at /data, the project's container_env (which may use RELEASE_COMMIT and
# RELEASE_TAG) and the role's cofre keys passed through from `cofre run`.
compose_file() {
    local role=$1 image=$2 port data_dir key line
    port=$(host_get "$role" port)
    port=${port:-$(default_port "$role")}
    data_dir=$(host_get "$role" data_dir)
    printf '# %s %s %s, written by just deploy\nname: %s\nservices:\n  %s:\n' "$PROJECT" "$role" "$image" \
        "$(compose_project_of "$role")" "$role"
    printf '    image: "%s"\n    restart: unless-stopped\n    ports:\n      - "127.0.0.1:%s:%s"\n' \
        "$image" "$port" "$(container_port "$role")"
    printf '    environment:\n'
    container_env "$role" | while IFS= read -r line; do
        [ -z "$line" ] || printf '      - "%s"\n' "$line"
    done
    for key in $(host_get "$role" cofre_keys); do printf '      - "%s"\n' "$key"; done
    if [ -n "$data_dir" ]; then printf '    volumes:\n      - "%s:/data"\n' "$data_dir"; fi
}

# runtime_built ROLE_FOLDER: the runtime a release was built for ("" for a release older than that).
runtime_built() { cat "$1/RUNTIME" 2>/dev/null || true; }

latest_file() { ls -1t "$@" 2>/dev/null | head -n 1 || true; }

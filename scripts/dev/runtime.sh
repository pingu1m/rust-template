# shellcheck shell=bash
# How a role runs on this machine, by its host profile's `runtime` (docs/dev-flow.md#host-profile):
#   process  a background process with a pid file (no service manager; does not survive a reboot)
#   launchd  a macOS user agent, label dev.<project>.<role>
#   systemd  a Linux user unit, <project>-<role>.service
# Every runtime starts `<DATA_HOME>/current-<role>/run`, so a swap of that link plus a restart
# changes the version. Sourced after lib.sh.

RELEASES="$DATA_HOME/releases"
STATE="$DATA_HOME/state"
LOGS="$DATA_HOME/logs"
RECEIPTS="$DATA_HOME/receipts"
BACKUPS="$DATA_HOME/backups"

runtime_of() {
    local runtime
    runtime=$(host_get "$1" runtime)
    case "$runtime" in
        process | launchd | systemd) printf '%s\n' "$runtime" ;;
        "") die "$EXIT_CONFIG" "$HOST_TOML: [$1] has no runtime (process, launchd or systemd)" ;;
        *) die "$EXIT_CONFIG" "$HOST_TOML: [$1] runtime '$runtime' is not process, launchd or systemd" ;;
    esac
}

current_link() { printf '%s/current-%s\n' "$DATA_HOME" "$1"; }
previous_link() { printf '%s/previous-%s\n' "$DATA_HOME" "$1"; }
label_of() { printf 'dev.%s.%s\n' "$PROJECT" "$1"; }
unit_of() { printf '%s-%s.service\n' "$PROJECT" "$1"; }
plist_of() { printf '%s/Library/LaunchAgents/%s.plist\n' "$HOME" "$(label_of "$1")"; }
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

stop_role() {
    local role=$1 runtime pid
    runtime=$(runtime_of "$role")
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
            mkdir -p "$(dirname "$(plist_of "$role")")"
            cat >"$(plist_of "$role")" <<EOF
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
            launchctl bootstrap "gui/$(id -u)" "$(plist_of "$role")"
            ;;
        systemd)
            local units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
            mkdir -p "$units"
            cat >"$units/$(unit_of "$role")" <<EOF
[Unit]
Description=$PROJECT $role (written by just deploy)

[Service]
ExecStart=$run
Restart=on-failure

[Install]
WantedBy=default.target
EOF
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

# write_receipt ROLE TAG COMMIT OUTCOME [FROM]: one JSON line per deploy or rollback.
write_receipt() {
    mkdir -p "$RECEIPTS"
    local file
    file="$RECEIPTS/$(now_utc)-$1-$2.json"
    printf '{"project":%s,"role":%s,"tag":%s,"commit":%s,"outcome":%s,"from":%s,"host":%s,"at":%s}\n' \
        "$(json_string "$PROJECT")" "$(json_string "$1")" "$(json_string "$2")" "$(json_string "$3")" \
        "$(json_string "$4")" "$(json_string "${5:-}")" "$(json_string "$(hostname)")" \
        "$(json_string "$(date -u +%Y-%m-%dT%H:%M:%SZ)")" >"$file"
    printf '%s\n' "$file"
}

# verify_release FOLDER: its files match the SHA256SUMS written when it was built.
verify_release() {
    [ -f "$1/SHA256SUMS" ] && (cd "$1" && sha256_of -c --quiet SHA256SUMS >/dev/null 2>&1)
}

latest_file() { ls -1t "$@" 2>/dev/null | head -n 1 || true; }

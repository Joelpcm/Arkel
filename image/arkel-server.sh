#!/bin/bash
# Entry point of the Arkel runtime image.
#
#   install [validate]   download or update the server files with SteamCMD
#   latest-build         print the build id Steam publishes for the server
#   run ARGS...          run one map; SIGTERM saves, verifies and exits
#   save                 save the world and verify it (exit 0 only if verified)
#
# Proton launch and save verification adapted from POK
# (https://github.com/Acekorneya/Ark-Survival-Ascended-Server), MIT License,
# Copyright (c) 2024 Korneya.
set -u

APP_ID=2430930
SERVER_DIR=/ark/server
BIN_DIR=$SERVER_DIR/ShooterGame/Binaries/Win64
SAVED_DIR=$SERVER_DIR/ShooterGame/Saved
LOG_FILE=$SAVED_DIR/Logs/ShooterGame.log
SAVE_TIMEOUT=${ARKEL_SAVE_TIMEOUT:-120}
SAVED_MARK=/tmp/arkel-saved
EXIT_TIMEOUT=${ARKEL_EXIT_TIMEOUT:-60}

say() { printf '[arkel] %s\n' "$*"; }

# What Proton's own launcher sets for a plain "runinprefix". Calling its Wine
# directly avoids the launcher rebuilding a 600 MB template prefix.
WINE_DIR=/opt/proton/files
wine_env() {
  export PATH=$WINE_DIR/bin:$PATH
  export LD_LIBRARY_PATH=$WINE_DIR/lib/x86_64-linux-gnu:$WINE_DIR/lib
  export WINEDLLPATH=$WINE_DIR/lib/vkd3d:$WINE_DIR/lib/wine
  export WINEPREFIX=/opt/compat/pfx
  export WINEDLLOVERRIDES="mscoree,mshtml=;winemenubuilder.exe=d"
  export WINEDEBUG=${WINEDEBUG:--all}
  export WINEESYNC=1 WINEFSYNC=1
  export SteamAppId=$APP_ID SteamGameId=$APP_ID
  export XDG_RUNTIME_DIR=/tmp/arkel-runtime
  mkdir -p "$XDG_RUNTIME_DIR"
  chmod 700 "$XDG_RUNTIME_DIR"
}

init_prefix() {
  wine_env
  wine64 wineboot.exe --init || true
  # A dedicated server draws nothing: with no display driver there is no need
  # for an X server.
  wine64 reg.exe add 'HKCU\Software\Wine\Drivers' /v Graphics /d null /f || true
  wineserver -w || true
  # Wine's exit codes are not reliable here; the registry files are.
  if [ ! -s "$WINEPREFIX/system.reg" ] || ! grep -q '"Graphics"="null"' "$WINEPREFIX/user.reg"; then
    say "ERROR: Wine did not create a complete prefix"
    return 1
  fi
}

steamcmd() { bash /opt/steamcmd/steamcmd.sh "$@"; }

install_server() {
  local attempt extra=()
  [ "${1:-}" = validate ] && extra=(validate)
  for attempt in 1 2 3; do
    say "install attempt $attempt"
    # SteamCMD can return 0 on failure, so its success line decides.
    if steamcmd +force_install_dir "$SERVER_DIR" +@sSteamCmdForcePlatformType windows \
        +login anonymous +app_update $APP_ID "${extra[@]}" +quit \
        | tee /tmp/steamcmd.out; grep -q "Success! App '$APP_ID'" /tmp/steamcmd.out; then
      say "installed"
      return 0
    fi
    sleep 5
  done
  say "ERROR: SteamCMD could not install the server"
  return 1
}

latest_build() {
  steamcmd +login anonymous +app_info_update 1 +app_info_print $APP_ID +quit > /tmp/appinfo.out 2>&1
  python3 - <<'PY'
import re, sys
text = open("/tmp/appinfo.out", errors="replace").read()
found = re.search(r'"branches"\s*\{\s*"public"\s*\{\s*"buildid"\s*"(\d+)"', text)
if not found:
    sys.exit("build id not found")
print("build=" + found.group(1))
PY
}

rcon() { python3 /opt/arkel/rcon.py "$@"; }

server_pid() {
  local proc
  for proc in /proc/[0-9]*; do
    if grep -qa 'ArkAscendedServer.exe' "$proc/cmdline" 2>/dev/null \
        && [ "$(cat "$proc/comm" 2>/dev/null)" != python3 ] \
        && [ "${proc#/proc/}" != "$$" ]; then
      echo "${proc#/proc/}"
      return 0
    fi
  done
  return 1
}

log_size() { stat -Lc %s "$LOG_FILE" 2>/dev/null || echo 0; }

# True when the log shows a completed save after byte $1.
saved_since() {
  tail -c "+$(($1 + 1))" "$LOG_FILE" 2>/dev/null | grep -qF 'World Save Complete'
}

wait_saved() {
  local from=$1 deadline=$((SECONDS + SAVE_TIMEOUT))
  while [ $SECONDS -lt $deadline ]; do
    saved_since "$from" && return 0
    sleep 1
  done
  return 1
}

save_world() {
  local from
  from=$(log_size)
  rcon saveworld || return 1
  if wait_saved "$from"; then
    say "save verified"
    date +%s > "$SAVED_MARK"
    return 0
  fi
  say "ERROR: the log never confirmed the save"
  return 1
}

SERVER_JOB=
TAIL_JOB=
STOPPING=0

finish() {
  [ -n "$TAIL_JOB" ] && kill "$TAIL_JOB" 2>/dev/null
  wineserver -k 2>/dev/null
  say "exit $1"
  exit "$1"
}

stop_server() {
  local deadline
  [ $STOPPING = 1 ] && return
  STOPPING=1
  say "stop requested"
  # The panel verifies a save right before stopping; do not repeat it.
  if [ -f "$SAVED_MARK" ] && [ $(($(date +%s) - $(cat "$SAVED_MARK"))) -lt 30 ]; then
    say "already saved"
  elif ! save_world; then
    if [ -n "$(server_pid)" ] && grep -qE 'Full Startup|advertising for join' "$LOG_FILE" 2>/dev/null; then
      # Keep running: the engine kills the container when the grace period
      # ends, and until then a later save may still succeed.
      say "ERROR: stop is not safe, the world was not saved"
      STOPPING=0
      return
    fi
    say "the map had not finished loading, nothing to save"
    finish 0
  fi
  rcon DoExit || true
  deadline=$((SECONDS + EXIT_TIMEOUT))
  while server_pid >/dev/null && [ $SECONDS -lt $deadline ]; do sleep 1; done
  server_pid >/dev/null && say "the server did not exit after saving, closing it"
  finish 0
}

run_server() {
  local pid code
  if [ ! -f "$BIN_DIR/ArkAscendedServer.exe" ]; then
    say "ERROR: server files are not installed"
    exit 3
  fi
  wine_env
  mkdir -p "$SAVED_DIR/Logs"
  # Start from an empty log so that old markers are never mistaken for new.
  if [ -f "$LOG_FILE" ]; then mv -f "$LOG_FILE" "$SAVED_DIR/Logs/ShooterGame-previous.log"; fi
  : > "$LOG_FILE"

  rm -f "$SAVED_MARK"
  trap stop_server TERM INT
  cd "$BIN_DIR" || exit 3
  say "starting"
  # The analytics SDK writes to the console all the time; the rest is kept to
  # explain a failed start.
  wine64 ArkAscendedServer.exe "$@" > >(grep --line-buffered -v GameAnalytics > /tmp/wine.log) 2>&1 &
  SERVER_JOB=$!
  tail -n +1 -F "$LOG_FILE" 2>/dev/null &
  TAIL_JOB=$!

  while kill -0 "$SERVER_JOB" 2>/dev/null; do
    wait "$SERVER_JOB"
    code=$?
  done
  # Wine's launcher can end before the game does.
  while pid=$(server_pid); do sleep 2; done
  [ $STOPPING = 1 ] && return
  say "server process ended by itself (code ${code:-unknown})"
  tail -n 20 /tmp/wine.log
  sleep 1
  finish 10
}

command=${1:-run}
[ $# -gt 0 ] && shift
case $command in
  init-prefix) init_prefix ;;
  install) install_server "$@" ;;
  latest-build) latest_build ;;
  save) save_world ;;
  rcon) rcon "$@" ;;
  run) run_server "$@" ;;
  *) say "unknown command: $command"; exit 2 ;;
esac

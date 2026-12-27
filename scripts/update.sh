#!/bin/bash
# Does what the panel asks for in Settings > Version: look for a new version,
# or install it. arkel-update.path starts it when DATA/update/request appears.
#
# The request is one word and nothing in it is run: what gets installed is
# always the newest release of the repository this folder comes from.
set -euo pipefail

step() { echo "step $1" >> "$ARKEL_UPDATE_STATE"; }
failed() { echo "failed $1" >> "$ARKEL_UPDATE_STATE"; exit 1; }
# Addresses can carry a password, and the panel shows the log.
clean() { sed -E 's|//[^/@ ]*@|//|g'; }

install() {
  step download
  # shellcheck source=scripts/releases.sh
  . scripts/releases.sh
  local tag code=0 errors
  errors=$(mktemp)
  if ! tag=$(latest_release 2> "$errors"); then code=10
  elif [ -z "$tag" ]; then code=12
  elif ! newer "${tag#v}" "$(folder_version)"; then code=13
  else use_release "$tag" 2>> "$errors" || code=$?
  fi
  clean < "$errors"
  rm -f "$errors"
  case "$code" in
    0) ;;
    10) failed offline ;;
    12) failed no_release ;;
    13) failed up_to_date ;;
    *) failed local_changes ;;
  esac
  ARKEL_ON_RELEASE=1 ./install.sh || code=$?
  case "$code" in
    0) ;;
    3) failed start ;;
    4) failed broken ;;
    *) failed build ;;
  esac
}

main() {
  cd "$(dirname "$(readlink -f "$0")")/.."
  local dir="${1:?usage: update.sh DATA_FOLDER}/update" request
  request=$(head -c 16 "$dir/request" | tr -dc '[:lower:]')
  rm -f "$dir/request"
  case "$request" in check | install) ;; *) exit ;; esac

  # install.sh adds its steps.
  export ARKEL_UPDATE_STATE="$dir/state"
  echo "$request $(date +%s)" > "$ARKEL_UPDATE_STATE"
  exec > "$dir/log" 2>&1
  # Signs of life, to tell when it was cut off.
  while sleep 30; do touch -c "$ARKEL_UPDATE_STATE"; done &
  # shellcheck disable=SC2064
  trap "kill $! 2> /dev/null || true" EXIT

  export GIT_TERMINAL_PROMPT=0
  GIT_SSH_COMMAND="$(git config core.sshCommand || echo ssh) -o BatchMode=yes"
  export GIT_SSH_COMMAND
  if [ "$request" = check ]; then
    scripts/news.sh 2>&1 | clean || failed offline
  else
    install
  fi
  echo "done" >> "$ARKEL_UPDATE_STATE"
}

# In one go: the update replaces this file while it runs.
main "$@"; exit

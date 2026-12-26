#!/bin/bash
# Tells the panel what the latest version of Arkel brings. Nothing is
# installed. arkel-news.timer runs it once a day.
#
# It uses your own access to the repository, and never asks for anything.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
export GIT_TERMINAL_PROMPT=0
export GIT_SSH_COMMAND="${GIT_SSH_COMMAND:-$(git config core.sshCommand || echo ssh)} -o BatchMode=yes"

timeout 120 git fetch --quiet origin HEAD
git show FETCH_HEAD:CHANGELOG.md | podman exec -i arkel arkel news

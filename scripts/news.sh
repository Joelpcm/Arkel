#!/bin/bash
# Tells the panel what the latest version of Arkel brings. Nothing is
# installed. arkel-news.timer runs it once a day.
#
# Only published versions count: see scripts/releases.sh. It uses your own
# access to the repository, and never asks for anything.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
export GIT_TERMINAL_PROMPT=0
export GIT_SSH_COMMAND="${GIT_SSH_COMMAND:-$(git config core.sshCommand || echo ssh)} -o BatchMode=yes"
# shellcheck source=scripts/releases.sh
. scripts/releases.sh

tag=$(latest_release)
# Nothing published yet: nothing to tell.
[ -n "$tag" ] || exit 0
timeout 120 git fetch --quiet --no-tags origin "refs/tags/$tag:refs/tags/$tag"
git show "$tag:CHANGELOG.md" | podman exec -i arkel arkel news

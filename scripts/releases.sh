#!/bin/bash
# Versions of Arkel are published as releases on GitHub, each one with a tag
# such as v0.3.0. Installing and updating take the newest one, never the work
# in progress of the repository. Read by install.sh, update.sh, news.sh and
# publish.sh, from the root of a git clone.

# The newest release on the repository, such as v0.3.0, or nothing.
latest_release() {
  timeout 120 git ls-remote --tags --refs origin 'v*' \
    | sed -nE 's|.*refs/tags/(v[0-9]+\.[0-9]+\.[0-9]+)$|\1|p' | sort -V | tail -n 1
}

# Version of the files in this folder.
folder_version() {
  sed -nE 's/^version = "([0-9]+\.[0-9]+\.[0-9]+)"$/\1/p' Cargo.toml | head -n 1
}

# Whether version $1 comes after version $2.
newer() {
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]
}

# Bring a release and put this folder on it. Fails with 10 when it cannot be
# downloaded, and with 11 when the folder has changes of its own.
use_release() {
  timeout 600 git fetch --quiet --no-tags origin "refs/tags/$1:refs/tags/$1" || return 10
  git diff --quiet HEAD -- || return 11
  git checkout --quiet --detach "$1" || return 11
}

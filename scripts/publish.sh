#!/bin/bash
# For the "Publicar versión" workflow: checks that the version written in
# Cargo.toml can be published and writes what it brings, from CHANGELOG.md,
# to the given file. Prints the version.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
# shellcheck source=scripts/releases.sh
. scripts/releases.sh

fail() { echo "::error::$*" >&2; exit 1; }
version=$(folder_version)
[ -n "$version" ] || fail "Cargo.toml has no version such as 1.2.3"
last=$(git tag --list 'v*' | sed -nE 's/^v([0-9]+\.[0-9]+\.[0-9]+)$/\1/p' | sort -V | tail -n 1)
if [ -n "$last" ] && ! newer "$version" "$last"; then
  fail "$version is already published or older than $last: raise the version in Cargo.toml, Cargo.lock and CHANGELOG.md"
fi
notes=$(awk -v title="## $version" '$0 == title { on = 1; next } on && /^## / { exit } on' CHANGELOG.md)
[ -n "$(printf '%s' "$notes" | tr -d '[:space:]')" ] || fail "CHANGELOG.md says nothing about $version"
printf '%s\n' "$notes" | sed '/./,$!d' > "${1:?usage: publish.sh NOTES_FILE}"
echo "$version"

#!/bin/bash
# For the "Publicar versión" workflow: checks that the version written in
# Cargo.toml can be published and writes what changed since the release before,
# from CHANGELOG.md, to the given file. Prints the version.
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

# What CHANGELOG.md says about one version.
section() { awk -v title="## $1" '$0 == title { on = 1; next } on && /^## / { exit } on' CHANGELOG.md | sed '/./,$!d'; }
[ -n "$(section "$version" | tr -d '[:space:]')" ] || fail "CHANGELOG.md says nothing about $version"

# Not every version gets published: all the ones since the last release count.
mapfile -t versions < <(sed -nE 's/^## ([0-9]+\.[0-9]+\.[0-9]+)$/\1/p' CHANGELOG.md)
{
  for each in "${versions[@]}"; do
    if [ -n "$last" ] && ! newer "$each" "$last"; then continue; fi
    printf '## %s\n\n%s\n\n' "$each" "$(section "$each")"
  done
  if [ -n "$last" ] && [ -n "${GITHUB_REPOSITORY:-}" ]; then
    echo "**Todos los cambios / Full changes**: $GITHUB_SERVER_URL/$GITHUB_REPOSITORY/compare/v$last...v$version"
  fi
} > "${1:?usage: publish.sh NOTES_FILE}"
echo "$version"

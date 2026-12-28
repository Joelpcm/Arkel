#!/bin/sh
# Runs Arkel with its settings. `install.sh` puts it in ~/.local/bin/arkel,
# for the service and for orders such as:  arkel reset-password USER
#
# The files of the game belong to the user inside the containers, one of the
# range of yours. In `podman unshare` the panel can reach them, and it is not
# root of the machine: only of what is yours. From there it keeps what it
# needs to write those files, and nothing can give it more.
set -eu
settings="${XDG_CONFIG_HOME:-$HOME/.config}/arkel/arkel.env"
[ -r "$settings" ] || { echo "$settings is missing: run install.sh again" >&2; exit 1; }
set -a
# shellcheck disable=SC1090
. "$settings"
set +a
exec podman unshare setpriv --no-new-privs --inh-caps=-all \
  --bounding-set=-all,+chown,+dac_override,+dac_read_search,+fowner \
  "$HOME/.local/lib/arkel/arkel" "$@"

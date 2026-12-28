#!/bin/bash
# Installs Arkel for the user that runs it, without root:
#
#   ./install.sh                     install the newest version, or update to it
#   ./install.sh --this-version      install the files of this folder as they are
#   ./install.sh --binary ./arkel    a program that you built, with the rest of this folder
#   ./install.sh --port 9000         another port for the panel (8080)
#   ./install.sh --data /mnt/ark     another folder for everything (~/arkel-data)
#   ./install.sh --backups /mnt/nas  another disk or NAS, to keep backups there too
#   ./install.sh --host-network      no private network; see docs/INSTALL.md
#   ./install.sh --behind-proxy      it is served over HTTPS by a reverse proxy
#   ./install.sh --no-https          without encryption, only behind a VPN or alike
#   ./install.sh --uninstall         stop and remove it, keeping the data
#
# It never uses sudo: when something is missing it says what to run.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

config="${XDG_CONFIG_HOME:-$HOME/.config}"
settings="$config/arkel/arkel.env"
user_units="$config/systemd/user"
service="$user_units/arkel.service"
program="$HOME/.local/lib/arkel/arkel"
# What people and the service run: the program with its settings.
order="$HOME/.local/bin/arkel"
releases="${ARKEL_RELEASES:-https://github.com/Joelpcm/Arkel/releases}"
# Until 0.4 the panel was a container too, and this was its unit.
units="$config/containers/systemd"
unit="$units/arkel.container"
wait_unit="$user_units/podman-user-wait-network-online.service.d"
port='' data='' backups='' network='' proxy='' https='' uninstall='' here='' binary=''
# To run the installer of another version with the same options.
options=("$@")

if [ -t 2 ]; then blue=$'\033[1;36m' red=$'\033[1;31m' plain=$'\033[0m'; else blue='' red='' plain=''; fi
say() { echo "$blue==>$plain $*"; }
fail() { echo "${red}Error:$plain $*" >&2; exit 1; }
# For the panel, when it is the one that asked (scripts/update.sh).
step() { if [ -n "${ARKEL_UPDATE_STATE:-}" ]; then echo "step $1" >> "$ARKEL_UPDATE_STATE"; fi; }
setting() { if [ -f "$settings" ]; then sed -nE "s/^$1=//p" "$settings" | tail -n 1; fi; }
set_setting() {
  if grep -q "^$1=" "$settings"; then sed -i "s|^$1=.*|$1=$2|" "$settings"; else echo "$1=$2" >> "$settings"; fi
}
# A setting from when it was a container.
before() { if [ -f "$unit" ]; then sed -nE "s|^$1|\\1|p" "$unit" | head -n 1; fi; }
logs() { journalctl --user -u arkel.service --since "@$1" -o cat --no-pager 2> /dev/null | grep -v '^\(arkel.service: \|Start\)' || true; }

while [ $# -gt 0 ]; do
  case "$1" in
    --port) port="${2:?--port needs a number}"; shift 2 ;;
    --data) data="${2:?--data needs a folder}"; shift 2 ;;
    --backups) backups="${2:?--backups needs a folder}"; shift 2 ;;
    --host-network) network=host; shift ;;
    --private-network) network=arkel; shift ;;
    --behind-proxy) proxy=true; shift ;;
    --no-proxy) proxy=false; shift ;;
    --https) https=true; shift ;;
    --no-https) https=false; shift ;;
    --binary) binary=$(realpath "${2:?--binary needs a file}"); here=1; shift 2 ;;
    --uninstall) uninstall=1; shift ;;
    --this-version) here=1; shift ;;
    -h | --help) sed -n '2,16s/^# \{0,1\}//p' "$0"; exit ;;
    *) fail "unknown option: $1 (see --help)" ;;
  esac
done

[ "$(id -u)" != 0 ] || fail "run it as a normal user, not as root: that is what keeps the machine safe.
  Create one with:  adduser ark   and sign in as it (su does not start its session)."
[ -d /run/systemd/system ] || fail "this installer needs systemd"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
systemctl --user show-environment > /dev/null 2>&1 \
  || fail "your user has no systemd session. Sign in directly (ssh or console) instead of using su or sudo."

if [ -n "$uninstall" ]; then
  folder=$(setting ARKEL_DATA_DIR)
  folder="${folder:-$(before 'Volume=(.*):/data$')}"
  systemctl --user stop arkel.service arkel-network.service 2> /dev/null || true
  systemctl --user disable --quiet arkel.service 2> /dev/null || true
  # Each map saves its world before closing.
  mapfile -t maps < <(podman ps -aq --filter label=arkel.managed)
  if [ ${#maps[@]} -gt 0 ]; then
    say "Closing the maps (each one saves first)"
    podman stop -t 300 "${maps[@]}" > /dev/null
    podman rm "${maps[@]}" > /dev/null
  fi
  systemctl --user disable --now --quiet arkel-news.timer arkel-update.path 2> /dev/null || true
  rm -f "$service" "$settings" "$program" "$order" "$unit" "$units/arkel.network" "$user_units"/arkel-news.{service,timer} "$user_units"/arkel-update.{service,path} "$wait_unit/arkel.conf"
  rmdir "$wait_unit" "$(dirname "$settings")" "$(dirname "$program")" 2> /dev/null || true
  systemctl --user daemon-reload
  podman network rm arkel > /dev/null 2>&1 || true
  podman rmi localhost/arkel:latest localhost/arkel-server:latest > /dev/null 2>&1 || true
  say "Arkel is gone. Your worlds and backups are still in ${folder:-the data folder}."
  echo "    To delete them too:  podman unshare rm -rf '${folder:-FOLDER}'"
  exit
fi

if [ -z "${ARKEL_UPDATE_STATE:-}" ] && [ "$(systemctl --user is-active arkel-update.service)" = activating ]; then
  fail "the panel is updating itself right now. See:  journalctl --user -u arkel-update"
fi

# ----------------------------------------------------------------- Version
# The newest published version, not whatever the folder has: the repository
# may hold work that is not finished.
# Whether what this folder has is a published version, with its program made.
published="${ARKEL_ON_RELEASE:-}"
if [ -z "$here" ] && [ -z "$published" ] && git remote get-url origin > /dev/null 2>&1; then
  # shellcheck source=scripts/releases.sh
  . scripts/releases.sh
  export GIT_TERMINAL_PROMPT=0
  tag=$(latest_release) || fail "could not reach the repository of Arkel to find its newest version.
  Check the internet connection, or install what this folder has with --this-version."
  mine=$(folder_version)
  if [ -z "$tag" ]; then
    say "No version has been published yet: installing what this folder has ($mine)"
  # Going back only before the first install: the data of a newer panel may
  # not suit an older one.
  elif newer "${tag#v}" "$mine" || { [ ! -f "$unit" ] && [ ! -f "$service" ] && newer "$mine" "${tag#v}"; }; then
    say "Getting Arkel ${tag#v}"
    code=0
    use_release "$tag" || code=$?
    case "$code" in
      0) ARKEL_ON_RELEASE=1 exec ./install.sh "${options[@]}" ;;
      10) fail "could not download Arkel ${tag#v}. Check the internet connection." ;;
      *) fail "this folder has changes of its own, so the new version is not put on top of them. See:  git status" ;;
    esac
  elif [ "${tag#v}" = "$mine" ]; then
    published=1
  fi
fi

# ------------------------------------------------------------ Requirements
[ "$(uname -m)" = x86_64 ] || fail "ARK servers only run on x86-64 machines"
packages="podman uidmap passt netavark aardvark-dns dbus-user-session curl"
command -v podman > /dev/null || fail "Podman is missing. On Debian or Ubuntu:
  sudo apt install $packages"
version=$(podman version --format '{{.Client.Version}}')
[ "$(printf '4.9\n%s\n' "$version" | sort -V | head -n 1)" = 4.9 ] || fail "Podman $version is too old: 4.9 or later is needed (Debian 13 has it)"
podman unshare true 2> /dev/null || fail "Podman does not work for your user. Check that it has a range of IDs:
  sudo usermod --add-subuids 100000-165535 --add-subgids 100000-165535 $USER
  podman system migrate"

listen=$(setting ARKEL_LISTEN)
port="${port:-${listen##*:}}"
port="${port:-$(before 'Environment=ARKEL_LISTEN=0\.0\.0\.0:([0-9]+)$')}"
port="${port:-$(before 'PublishPort=([0-9]+):8080$')}"
port="${port:-8080}"
if ! [[ "$port" =~ ^[0-9]{4,5}$ ]] || [ "$port" -lt 1024 ] || [ "$port" -gt 65535 ]; then
  fail "use a port from 1024 to 65535"
fi
data="${data:-$(setting ARKEL_DATA_DIR)}"
data="${data:-$(before 'Volume=(.*):/data$')}"
data=$(realpath -m "${data:-$HOME/arkel-data}")
[[ "$data" =~ ^/[A-Za-z0-9._/-]+$ ]] || fail "use a folder without spaces or symbols: $data"
backups="${backups:-$(setting ARKEL_BACKUP_DIR)}"
backups="${backups:-$(before 'Volume=(.*):/backups$')}"
if [ -n "$backups" ]; then
  backups=$(realpath -m "$backups")
  [[ "$backups" =~ ^/[A-Za-z0-9._/-]+$ ]] || fail "use a folder without spaces or symbols: $backups"
  # Not created: a disk that is not mounted would go unnoticed.
  if [ ! -d "$backups" ] || [ ! -w "$backups" ]; then
    fail "$backups does not exist or your user cannot write in it"
  fi
fi
network="${network:-$(setting ARKEL_NETWORK)}"
network="${network:-$(before 'Environment=ARKEL_NETWORK=(.*)$')}"
network="${network:-arkel}"
proxy="${proxy:-$(setting ARKEL_TRUST_PROXY)}"
proxy="${proxy:-$(before 'Environment=ARKEL_TRUST_PROXY=(.*)$')}"
https="${https:-$(setting ARKEL_HTTPS)}"
https="${https:-$(before 'Environment=ARKEL_HTTPS=(.*)$')}"

if [ "$network" = arkel ]; then
  [ -c /dev/net/tun ] || fail "/dev/net/tun is missing, and Podman's private network needs it.
  In a Proxmox container add it in Resources > Add > Device Passthrough > /dev/net/tun
  and restart the container, or use --host-network (read docs/INSTALL.md first)."
fi

mkdir -p "$data" 2> /dev/null || fail "your user cannot create $data"
# Now, and not after building the images, which takes a while. Without -R:
# the files of the game belong to the user inside its container.
for path in "$data" "$data/arkel.db" "$data/secret.key" "$data/update"; do
  [ ! -e "$path" ] || [ -w "$path" ] || fail "your user cannot write in $path. If it is yours, give it back with:
  sudo chown $(id -un): $path"
done
free=$(df --output=avail -BG "$data" | tail -n 1 | tr -dc 0-9)
[ "$free" -ge 25 ] || say "Warning: only $free GB free in $data. The game needs 20 GB, plus worlds and backups."
systemctl --user enable --now --quiet podman.socket

# ------------------------------------------------- The program and the image
step build
log=$(mktemp)
# Set while the panel is closed to change its version.
changing=''
work=$(mktemp -d)
trap 'code=$?; rm -rf "$log" "$work"; [ -z "$changing" ] || go_back; exit $code' EXIT
build() {
  if ! podman build --network host --layers=false "$@" > "$log" 2>&1; then
    tail -n 30 "$log" >&2
    fail "the image could not be built"
  fi
}

# With the name twice: with only one, Podman takes away all of them.
untag() { podman untag "localhost/$1" "localhost/$1" 2> /dev/null || true; }
image_id() { podman image inspect --format '{{.Id}}' "localhost/$1" 2> /dev/null || true; }

# What a build that was cut off left behind takes a lot of room.
podman rm -f {node,rust,debian}-working-container > /dev/null 2>&1 || true

# Apart: until everything is ready nothing uses it.
new=$(sed -nE 's/^version = "(.+)"$/\1/p' Cargo.toml | head -n 1)
if [ -n "$binary" ]; then
  cp "$binary" "$work/arkel"
elif [ -n "$published" ]; then
  say "Downloading Arkel $new"
  for file in arkel-linux-amd64.tar.gz SHA256SUMS; do
    curl -fsSL --retry 3 -o "$work/$file" "$releases/download/v$new/$file" \
      || fail "could not download $releases/download/v$new/$file"
  done
  (cd "$work" && sha256sum --check --quiet --ignore-missing SHA256SUMS) || fail "the download is damaged: try again"
  tar -xzf "$work/arkel-linux-amd64.tar.gz" -C "$work" arkel
else
  say "Building the panel from this folder (a few minutes)"
  build --label arkel.source=panel -f deploy/Containerfile -t localhost/arkel:next .
  podman run --rm --network none --entrypoint cat localhost/arkel:next /usr/local/bin/arkel > "$work/arkel"
  podman rmi localhost/arkel:next > /dev/null 2>&1 || true
fi
chmod 755 "$work/arkel"
"$work/arkel" --version > /dev/null || fail "this program does not work in this machine"

# Downloading Proton takes a while: only when image/ has changed.
sum=$(find image -type f -not -path 'image/fake/*' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c 1-16)
source_of() { podman image inspect --format '{{index .Labels "arkel.source"}}' "localhost/$1" 2> /dev/null || true; }
if [ "$(source_of arkel-server:latest)" = "$sum" ]; then
  untag arkel-server:next
elif [ "$(source_of arkel-server:next)" != "$sum" ]; then
  say "Building the image of the maps (about 1 GB, a few minutes)"
  build --label "arkel.source=$sum" -t localhost/arkel-server:next image
fi

# ------------------------------------------------------------------ Safety
healthy() {
  # Three times in a row: one that dies and starts again also answers at times.
  local good=0
  for _ in $(seq 90); do
    # From 0.5 on it is a program; the one to go back to may be a container.
    if systemctl --user is-active --quiet arkel.service \
      && if [ -f "$order" ]; then "$order" health; else podman exec arkel arkel health; fi 2> /dev/null; then
      good=$((good + 1))
    else
      good=0
    fi
    [ "$good" -lt 3 ] || return 0
    ! systemctl --user is-failed --quiet arkel.service || return 1
    sleep 1
  done
  return 1
}

# What there was, in case the new version does not work.
keep="$data/update/previous"
old_maps=$(image_id arkel-server:latest)
put_aside() {
  local file
  rm -rf "$keep" && mkdir -p "$keep/units" && chmod 700 "$data/update" || return 1
  if [ -f "$unit" ]; then cp -a "$units"/arkel.* "$keep/units/" || return 1; fi
  for file in "$service" "$settings" "$program" "$order"; do
    [ ! -f "$file" ] || cp -a --parents "$file" "$keep/" || return 1
  done
  if [ -f "$data/arkel.db" ]; then cp -a "$data"/arkel.db* "$keep/"; fi
}
go_back() {
  local file
  changing=''
  say "The new version does not work: going back to the one there was"
  logs "$since" | tail -n 15
  systemctl --user stop arkel.service || true
  systemctl --user disable --quiet arkel.service 2> /dev/null || true
  [ -z "$old_maps" ] || podman tag "$old_maps" localhost/arkel-server:latest
  if [ -f "$keep/arkel.db" ]; then
    # Moved, not copied: there may be no room left.
    rm -f "$data"/arkel.db-*
    mv "$keep"/arkel.db* "$data/"
  fi
  for file in "$service" "$settings" "$program" "$order"; do
    rm -f "$file"
    [ ! -f "$keep$file" ] || mv "$keep$file" "$file"
  done
  if [ -f "$keep/units/arkel.container" ]; then
    mkdir -p "$units"
    mv "$keep"/units/arkel.* "$units/"
  fi
  systemctl --user daemon-reload
  [ ! -f "$service" ] || systemctl --user enable --quiet arkel.service
  systemctl --user reset-failed arkel.service 2> /dev/null || true
  if systemctl --user restart arkel.service && healthy; then
    podman image prune -f --filter label=arkel.source > /dev/null || true
    say "The version there was is running again, with everything as it was."
    exit 3
  fi
  echo "${red}Error:$plain it does not start either. See:  journalctl --user -u arkel -n 50" >&2
  exit 4
}

# ----------------------------------------------------------------- Service
step start
say "Starting it"
fresh=''
[ -f "$data/arkel.db" ] || fresh=1
since=$(date +%s)
if [ -f "$unit" ] || [ -f "$service" ]; then
  # The maps stay open: they are not part of this service.
  systemctl --user stop arkel.service
  put_aside || { systemctl --user start arkel.service; fail "there is no room for a copy of the panel in $data"; }
  changing=1
fi
if [ -n "$(image_id arkel-server:next)" ]; then
  podman tag localhost/arkel-server:next localhost/arkel-server:latest
  untag arkel-server:next
fi
was_container=''
if [ -f "$unit" ]; then
  was_container=1
  # Forgotten by systemd too, to make the network again if this goes back.
  systemctl --user stop arkel-network.service 2> /dev/null || true
  rm -f "$units"/arkel.{container,network}
fi
mkdir -p "$user_units" "$(dirname "$settings")" "$(dirname "$program")" "$(dirname "$order")"
mv -f "$work/arkel" "$program"
install -m 755 deploy/arkel.sh "$order"
cp deploy/systemd/arkel.service "$service"
[ -f "$settings" ] || install -m 600 deploy/arkel.env "$settings"
set_setting ARKEL_DATA_DIR "$data"
set_setting ARKEL_LISTEN "0.0.0.0:$port"
set_setting ARKEL_NETWORK "$network"
set_setting ARKEL_HTTPS "${https:-true}"
set_setting ARKEL_TRUST_PROXY "${proxy:-false}"
set_setting ARKEL_SECURE_COOKIES "${proxy:-false}"
[ -z "$backups" ] || set_setting ARKEL_BACKUP_DIR "$backups"
mkdir -p "$wait_unit"
cp deploy/systemd/podman-user-wait-network-online.conf "$wait_unit/arkel.conf"
# To look for new versions, and install them when the panel asks, with your
# access to the repository.
if [[ "$PWD" =~ ^/[A-Za-z0-9._/-]+$ ]] && git remote get-url origin > /dev/null 2>&1; then
  set_setting ARKEL_SOURCE_DIR "$PWD"
  set_setting ARKEL_UPDATES true
  mkdir -p "$data/update"
  for name in arkel-news.service arkel-news.timer arkel-update.service arkel-update.path; do
    sed -e "s|%h/Arkel|$PWD|" -e "s|%h/arkel-data|$data|" "deploy/systemd/$name" > "$user_units/$name"
  done
fi
systemctl --user daemon-reload
systemctl --user enable --quiet arkel.service
if ! systemctl --user restart arkel.service || ! healthy; then
  fail "it did not start. See:  journalctl --user -u arkel -n 50"
fi
changing=''

linger=$(loginctl show-user "$(id -un)" --property=Linger --value 2> /dev/null || echo no)
if [ "$linger" != yes ] && ! loginctl enable-linger 2> /dev/null; then
  say "One more thing, so that it keeps running when you sign out and starts with the machine:"
  echo "    sudo loginctl enable-linger $(id -un)"
fi

if [ -f "$user_units/arkel-update.path" ]; then
  rm -f "$data/update/request"
  systemctl --user enable --quiet arkel-news.timer arkel-update.path
  systemctl --user restart arkel-news.timer arkel-update.path
  scripts/news.sh 2> "$log" || say "Could not look for new versions of Arkel: $(tail -n 1 "$log")"
fi

if [ -n "$was_container" ]; then
  # What only served to build the panel here. Whatever else uses it, stays.
  podman rmi localhost/arkel:latest docker.io/library/node:22-trixie-slim docker.io/library/rust:1-slim-trixie \
    > /dev/null 2>&1 || true
fi
# The images that these ones replace.
podman image prune -f --filter label=arkel.source > /dev/null || true

address=$(ip -4 route get 1.1.1.1 2> /dev/null | sed -nE 's/.* src ([0-9.]+).*/\1/p' | head -n 1 || true)
scheme=https
[ "$https" != false ] || scheme=http
say "Arkel is running:  $scheme://${address:-localhost}:$port"
if [ "$scheme" = https ] && [ "$proxy" != true ] && [ ! -f "$data/tls/own.crt" ]; then
  echo "    The browser warns the first time, as Arkel makes its own certificate: go on"
  echo "    to the page. Settings > Secure connection explains how to remove the warning."
fi
code=$(logs "$since" | sed -nE 's/.*setup code: ([0-9a-f]+).*/\1/p' | tail -n 1)
if [ -n "$code" ]; then
  echo "    Setup code, to create the first user:  $code"
elif [ -n "$fresh" ]; then
  echo "    The setup code is in:  journalctl --user -u arkel"
fi
echo "    Its settings are in $settings"

#!/bin/bash
# Installs Arkel for the user that runs it, without root:
#
#   ./install.sh                     install, or update after `git pull`
#   ./install.sh --port 9000         another port for the panel (8080)
#   ./install.sh --data /mnt/ark     another folder for everything (~/arkel-data)
#   ./install.sh --backups /mnt/nas  another disk or NAS, to keep backups there too
#   ./install.sh --host-network      no private network; see docs/INSTALL.md
#   ./install.sh --behind-proxy      it is served over HTTPS by a reverse proxy
#   ./install.sh --uninstall         stop and remove it, keeping the data
#
# It never uses sudo: when something is missing it says what to run.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

units="${XDG_CONFIG_HOME:-$HOME/.config}/containers/systemd"
unit="$units/arkel.container"
news="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
port='' data='' backups='' network='' proxy='' uninstall=''

say() { printf '\033[1;36m==>\033[0m %s\n' "$*"; }
fail() { printf '\033[1;31mError:\033[0m %s\n' "$*" >&2; exit 1; }
# A setting of the unit that is already installed.
current() { if [ -f "$unit" ]; then sed -nE "s|^$1|\\1|p" "$unit" | head -n 1; fi; }

while [ $# -gt 0 ]; do
  case "$1" in
    --port) port="${2:?--port needs a number}"; shift 2 ;;
    --data) data="${2:?--data needs a folder}"; shift 2 ;;
    --backups) backups="${2:?--backups needs a folder}"; shift 2 ;;
    --host-network) network=host; shift ;;
    --private-network) network=arkel; shift ;;
    --behind-proxy) proxy=true; shift ;;
    --no-proxy) proxy=false; shift ;;
    --uninstall) uninstall=1; shift ;;
    -h | --help) sed -n '2,13s/^# \{0,1\}//p' "$0"; exit ;;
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
  folder=$(current 'Volume=(.*):/data$')
  systemctl --user stop arkel.service 2> /dev/null || true
  # Each map saves its world before closing.
  mapfile -t maps < <(podman ps -aq --filter label=arkel.managed)
  if [ ${#maps[@]} -gt 0 ]; then
    say "Closing the maps (each one saves first)"
    podman stop -t 300 "${maps[@]}" > /dev/null
    podman rm "${maps[@]}" > /dev/null
  fi
  systemctl --user disable --now --quiet arkel-news.timer 2> /dev/null || true
  rm -f "$unit" "$units/arkel.network" "$news"/arkel-news.{service,timer}
  systemctl --user daemon-reload
  podman network rm arkel > /dev/null 2>&1 || true
  podman rmi localhost/arkel:latest localhost/arkel-server:latest > /dev/null 2>&1 || true
  say "Arkel is gone. Your worlds and backups are still in ${folder:-the data folder}."
  echo "    To delete them too:  podman unshare rm -rf '${folder:-FOLDER}'"
  exit
fi

# ------------------------------------------------------------ Requirements
[ "$(uname -m)" = x86_64 ] || fail "ARK servers only run on x86-64 machines"
packages="podman uidmap passt netavark aardvark-dns dbus-user-session"
command -v podman > /dev/null || fail "Podman is missing. On Debian or Ubuntu:
  sudo apt install $packages"
version=$(podman version --format '{{.Client.Version}}')
[ "$(printf '4.9\n%s\n' "$version" | sort -V | head -n 1)" = 4.9 ] || fail "Podman $version is too old: 4.9 or later is needed (Debian 13 has it)"
podman unshare true 2> /dev/null || fail "Podman does not work for your user. Check that it has a range of IDs:
  sudo usermod --add-subuids 100000-165535 --add-subgids 100000-165535 $USER
  podman system migrate"

port="${port:-$(current 'Environment=ARKEL_LISTEN=0\.0\.0\.0:([0-9]+)$')}"
port="${port:-$(current 'PublishPort=([0-9]+):8080$')}"
port="${port:-8080}"
if ! [[ "$port" =~ ^[0-9]{4,5}$ ]] || [ "$port" -lt 1024 ] || [ "$port" -gt 65535 ]; then
  fail "use a port from 1024 to 65535"
fi
data="${data:-$(current 'Volume=(.*):/data$')}"
data=$(realpath -m "${data:-$HOME/arkel-data}")
[[ "$data" =~ ^/[A-Za-z0-9._/-]+$ ]] || fail "use a folder without spaces or symbols: $data"
backups="${backups:-$(current 'Volume=(.*):/backups$')}"
if [ -n "$backups" ]; then
  backups=$(realpath -m "$backups")
  [[ "$backups" =~ ^/[A-Za-z0-9._/-]+$ ]] || fail "use a folder without spaces or symbols: $backups"
  # Not created: a disk that is not mounted would go unnoticed.
  if [ ! -d "$backups" ] || [ ! -w "$backups" ]; then
    fail "$backups does not exist or your user cannot write in it"
  fi
fi
network="${network:-$(current 'Environment=ARKEL_NETWORK=(.*)$')}"
network="${network:-arkel}"
proxy="${proxy:-$(current 'Environment=ARKEL_TRUST_PROXY=(.*)$')}"

if [ "$network" = arkel ]; then
  [ -c /dev/net/tun ] || fail "/dev/net/tun is missing, and Podman's private network needs it.
  In a Proxmox container add it in Resources > Add > Device Passthrough > /dev/net/tun
  and restart the container, or use --host-network (read docs/INSTALL.md first)."
  [ -n "$(podman info --format '{{.Host.NetworkBackendInfo.DNS.Path}}' 2> /dev/null)" ] \
    || fail "aardvark-dns is missing: the panel uses it to find each map. On Debian or Ubuntu:
  sudo apt install netavark aardvark-dns"
fi

mkdir -p "$data" "$units"
free=$(df --output=avail -BG "$data" | tail -n 1 | tr -dc 0-9)
[ "$free" -ge 25 ] || say "Warning: only $free GB free in $data. The game needs 20 GB, plus worlds and backups."
systemctl --user enable --now --quiet podman.socket

# ------------------------------------------------------------------ Images
log=$(mktemp)
trap 'rm -f "$log"' EXIT
build() {
  if ! podman build --network host --layers=false "$@" > "$log" 2>&1; then
    tail -n 30 "$log" >&2
    fail "the image could not be built"
  fi
}

# Downloading Proton takes a while: only when image/ has changed.
sum=$(find image -type f -not -path 'image/fake/*' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c 1-16)
built=$(podman image inspect --format '{{index .Labels "arkel.source"}}' localhost/arkel-server:latest 2> /dev/null || true)
if [ "$built" != "$sum" ]; then
  say "Building the image of the maps (about 1 GB, a few minutes)"
  build --label "arkel.source=$sum" -t localhost/arkel-server:latest image
fi
say "Building the panel (a few minutes)"
build --label arkel.source=panel -f deploy/Containerfile -t localhost/arkel:latest .

# ----------------------------------------------------------------- Service
say "Starting it"
fresh=''
[ -f "$data/arkel.db" ] || fresh=1
sed -e "s|%h/arkel-data|$data|g" -e "s|^PublishPort=.*|PublishPort=$port:8080|" \
  deploy/quadlet/arkel.container > "$unit"
if [ "$network" = host ]; then
  sed -i -E \
    -e 's|^Network=.*|Network=host|' \
    -e "s|^PublishPort=.*|Environment=ARKEL_LISTEN=0.0.0.0:$port|" \
    -e 's|^(Environment=ARKEL_NETWORK)=.*|\1=host|' "$unit"
  rm -f "$units/arkel.network"
else
  cp deploy/quadlet/arkel.network "$units/"
fi
if [ "$proxy" = true ]; then
  sed -i '/^Environment=ARKEL_NETWORK=/a Environment=ARKEL_TRUST_PROXY=true\nEnvironment=ARKEL_SECURE_COOKIES=true' "$unit"
fi
if [ -n "$backups" ]; then
  sed -i "/^Environment=ARKEL_NETWORK=/a Volume=$backups:/backups\nEnvironment=ARKEL_BACKUP_DIR=/backups" "$unit"
fi
# To tell when there is a new version, with your access to the repository.
if [[ "$PWD" =~ ^/[A-Za-z0-9._/-]+$ ]] && git remote get-url origin > /dev/null 2>&1; then
  sed -i "/^Environment=ARKEL_NETWORK=/a Environment=ARKEL_SOURCE_DIR=$PWD" "$unit"
  mkdir -p "$news"
  sed "s|%h/Arkel|$PWD|" deploy/systemd/arkel-news.service > "$news/arkel-news.service"
  cp deploy/systemd/arkel-news.timer "$news/"
fi
systemctl --user daemon-reload
since=$(date +%s)
systemctl --user restart arkel.service || fail "it did not start. See:  journalctl --user -u arkel -n 50"

linger=$(loginctl show-user "$(id -un)" --property=Linger --value 2> /dev/null || echo no)
if [ "$linger" != yes ] && ! loginctl enable-linger 2> /dev/null; then
  say "One more thing, so that it keeps running when you sign out and starts with the machine:"
  echo "    sudo loginctl enable-linger $(id -un)"
fi

for _ in $(seq 30); do
  podman exec arkel arkel health 2> /dev/null && break
  sleep 1
done
podman exec arkel arkel health 2> /dev/null || fail "the panel does not answer. See:  podman logs arkel"

if [ -f "$news/arkel-news.timer" ]; then
  systemctl --user enable --now --quiet arkel-news.timer
  scripts/news.sh 2> "$log" || say "Could not look for new versions of Arkel: $(tail -n 1 "$log")"
fi

# The images that these ones replace.
podman image prune -f --filter label=arkel.source > /dev/null || true

address=$(ip -4 route get 1.1.1.1 2> /dev/null | sed -nE 's/.* src ([0-9.]+).*/\1/p' | head -n 1 || true)
say "Arkel is running:  http://${address:-localhost}:$port"
code=$(podman logs --since "$since" arkel 2>&1 | sed -nE 's/.*setup code: ([0-9a-f]+).*/\1/p' | tail -n 1)
if [ -n "$code" ]; then
  echo "    Setup code, to create the first user:  $code"
elif [ -n "$fresh" ]; then
  echo "    The setup code is in:  podman logs arkel"
fi

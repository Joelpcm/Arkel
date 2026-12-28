<div align="center">
  <img src="web/static/icon.svg" alt="" width="112" height="112" />

  # Arkel

  **A self-hosted web panel for your ARK: Survival Ascended servers**

  [Español](README.es.md)
</div>

---

Arkel creates and manages ARK: Survival Ascended (ASA) servers from the browser. You choose the map, the name and how you want to play; the panel downloads the game, configures it, assigns the ports and starts it. No files to edit, no terminal.

## What it does

- **One server per map**, each in its own rootless Podman container. The game installation (14 GB) is shared by all of them.
- **Creation wizard** with starting points (official, solo or with friends…) and 185 explained settings. You can also edit the INI files by hand.
- **Editors like the ones in Ark Server Manager**: engrams, creatures, spawn areas, items and recipes, loot crates, levels and points per level. You pick from lists taken from the installed game and your mods, without typing classes.
- **Settings history**, with a way back, and **templates** to take your loot, levels or creatures to another server.
- **A page for your friends**: a link, with no account, with the map, who is playing and the next restart.
- **Players**: history, time played, bans, whitelist and admins.
- **In-game chat**: read what the players write and answer them from the web. Automatic **welcome and rules** for whoever comes in.
- **Live console** and the usual commands one click away.
- **Safe shutdown**: a map is not stopped until the game confirms that it has saved.
- **Backups** by hand, scheduled and before every delicate change (updating ARK, adding or removing mods), restored with one click, whole or just one player or tribe. Import saves from another server or from single player.
- **Backups elsewhere**: another disk, a NAS, Nextcloud (WebDAV) or any S3-compatible cloud. The panel itself is backed up too, encrypted.
- **Updates** of ARK by hand or automatic, with a countdown in the chat, a backup first and a restart. Those of the panel itself, with a button and a way back if something fails.
- **Census of the map**: how many creatures there are of each species, where they are, their levels and whether any has disappeared, read from the saved world.
- **Tribe log**: tames, deaths, destruction and members of each one.
- **Events** that come and go by themselves: multipliers and the seasonal ones of the game (Christmas, Halloween…), and scheduled tasks: backups, restarts, messages, wild dino renewal.
- **Mods** from CurseForge and modded maps: search, sort and update.
- **Clusters** to travel between maps, with messages, backups and settings for all of them at once.
- **Duplicate a server**, with or without its world.
- **Watchdog**: brings crashed maps back and tells you on Discord. It also warns before the disk fills up and shows what takes it, and when there is a new version of Arkel.
- **Users and roles**, for the whole panel or for a single server, with two-step verification and an activity log.
- **Check-up** that says how to fix each thing, and a file without passwords to ask for help.
- **Invitations**: a link for each person to create their own account.
- In Spanish and English, and made for phones too.

## Requirements

| | |
| --- | --- |
| System | x86-64 Linux with systemd. Tested on Debian 13 |
| Podman | 4.9 or later (tested with 5.4), rootless |
| Memory | About 11 GB per map without players; 16 GB or more is better |
| Disk | 25 GB free to start, plus worlds and backups |

## Install

As a normal user, not root:

```bash
sudo apt install git podman uidmap passt netavark aardvark-dns dbus-user-session
git clone https://github.com/Joelpcm/Arkel.git
cd Arkel
./install.sh
```

It installs the latest version published in [Releases](https://github.com/Joelpcm/Arkel/releases), not unfinished work in the repository. It ends by showing the address of the panel and a code to create the first user. New versions are installed from the panel itself, with a button. Run `./install.sh --help` for the options.

The full guide, with the steps for Proxmox, is in [docs/INSTALL.md](docs/INSTALL.md), and daily use and common problems in [docs/GUIA.md](docs/GUIA.md). Both are in Spanish for now.

## Security

- Nothing runs as root, and the game runs as a different user from the one that controls Podman.
- The panel only creates containers from its own image, with folders it works out itself; no path ever comes from the web.
- RCON is never published: only the panel uses it, over an internal network.
- No default passwords. Sign-in attempts are limited.
- The panel is always encrypted (HTTPS), also at home. The browser warns the first time, as Arkel makes its own certificate ([remove the warning](docs/INSTALL.md#conexión-cifrada-https), in Spanish).
- To come in from outside, a VPN or a reverse proxy is better than opening the panel's port ([how](docs/INSTALL.md#acceso-desde-fuera), in Spanish).

## Development

Rust (Axum, Tokio, SQLite) and Svelte 5. The binary carries the interface inside.

```bash
(cd web && npm ci && npm run build)
cargo run
scripts/check.sh   # the same checks as CI
```

The design is in [docs/DISENO.md](docs/DISENO.md), in Spanish.

### Publishing a version

Installations only get published versions, so what is pushed to `main` reaches nobody until it is published:

1. On `main`, raise the version in `Cargo.toml` (and `Cargo.lock`) and write what it brings in `CHANGELOG.md`, under `## 1.2.3`.
2. On GitHub: *Actions → Publicar versión → Run workflow*, on `main`.

It runs the same checks as CI and, if all goes well, creates the release `v1.2.3`. Its notes are everything the CHANGELOG says since the release before, with a link to the changes in the code. It refuses a version that is already published or that the CHANGELOG says nothing about. Panels see it within a day, or at once with *Look now* (Settings → Version).

## License

Arkel is **source-available** under the [PolyForm Noncommercial License 1.0.0](LICENSE): you can use, study and modify it for any noncommercial purpose. Third-party code keeps its own license, listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Not affiliated with Studio Wildcard, Snail Games or Valve. ARK: Survival Ascended belongs to its owners.

#!/usr/bin/env python3
"""Minimal Source RCON client used inside the container for verified shutdowns.

The password is read from GameUserSettings.ini so that it never appears in the
environment or in the process list.
"""
import socket
import struct
import sys

INI = "/ark/server/ShooterGame/Saved/Config/WindowsServer/GameUserSettings.ini"


def settings(path):
    found, section = {}, ""
    with open(path, encoding="utf-8-sig", errors="replace") as handle:
        for raw in handle:
            line = raw.strip()
            if line.startswith("["):
                section = line.lower()
            elif section == "[serversettings]" and "=" in line and line[0] not in ";#":
                key, value = line.split("=", 1)
                found[key.strip().lower()] = value.strip()
    return found


def exactly(sock, size):
    data = b""
    while len(data) < size:
        chunk = sock.recv(size - len(data))
        if not chunk:
            raise ConnectionError("connection closed")
        data += chunk
    return data


def send(sock, ident, kind, body):
    payload = struct.pack("<ii", ident, kind) + body.encode() + b"\0\0"
    sock.sendall(struct.pack("<i", len(payload)) + payload)


def receive(sock):
    size = struct.unpack("<i", exactly(sock, 4))[0]
    if not 10 <= size <= 1 << 20:
        raise ValueError("invalid packet size")
    data = exactly(sock, size)
    ident, kind = struct.unpack("<ii", data[:8])
    return ident, kind, data[8:-2].decode("utf-8", "replace")


def main():
    config = settings(INI)
    port = int(config.get("rconport", "27020"))
    with socket.create_connection(("127.0.0.1", port), timeout=10) as sock:
        sock.settimeout(60)
        send(sock, 1, 3, config.get("serveradminpassword", ""))
        while True:
            ident, kind, _ = receive(sock)
            if kind == 2:
                break
        if ident == -1:
            sys.exit("RCON authentication rejected")
        send(sock, 2, 2, " ".join(sys.argv[1:]))
        print(receive(sock)[2].strip())


try:
    main()
except (OSError, ValueError) as error:
    sys.exit(f"RCON failed: {error}")

#!/bin/bash
# Builds what a release carries: arkel-linux-amd64.tar.gz and SHA256SUMS, in
# the root of the repository. It needs Node and Rust.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
(cd web && npm ci --no-audit --no-fund && npm run build)
cargo build --release --locked
package=$(mktemp -d)
trap 'rm -rf "$package"' EXIT
scripts/licenses.py "$package/THIRD-PARTY-LICENSES"
cp target/release/arkel LICENSE THIRD_PARTY_NOTICES.md "$package/"
tar -czf arkel-linux-amd64.tar.gz --owner=0 --group=0 -C "$package" arkel LICENSE THIRD_PARTY_NOTICES.md THIRD-PARTY-LICENSES
sha256sum arkel-linux-amd64.tar.gz > SHA256SUMS

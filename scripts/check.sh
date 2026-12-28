#!/bin/bash
# The same checks as CI, to run before every push.
set -eu
cd "$(dirname "$0")/.."
(cd web && npm run lint && npm run check && npm test && npm run build)
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
shellcheck install.sh image/*.sh scripts/*.sh deploy/arkel.sh
python3 -m py_compile image/*.py scripts/*.py

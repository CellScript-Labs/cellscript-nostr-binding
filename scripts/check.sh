#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR NOSTR_ORIGIN_RESEARCH
./scripts/prepare.sh
cargo fmt --check
cargo run --locked
cmp target/compiler.json docs/compiler.json
./scripts/upstream.sh
cargo test --locked --tests -- --test-threads=1

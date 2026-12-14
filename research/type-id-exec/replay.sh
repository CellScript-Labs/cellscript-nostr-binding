#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/type-id-exec
cmp compiler.rev "$lab/compiler.rev"
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR NOSTR_ORIGIN_RESEARCH
./scripts/prepare.sh
cargo run --locked
cmp docs/compiler.json target/compiler.json
cargo build --locked --example cellc
(
  cd "$lab"
  ../../target/debug/examples/cellc build --production --locked --entry-action verify
  ../../target/debug/examples/cellc verify-artifact build/main.elf --production --artifact-assurance independent --verify-sources --json \
    >../../target/origin-verification.json
  sha256sum --check artifact.sha256
)
NOSTR_ORIGIN_RESEARCH=1 cargo test --locked --test pair -- --test-threads=1
cmp "$lab/results.json" target/results-origin.json

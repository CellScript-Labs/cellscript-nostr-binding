#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/type-id-exec
candidate=$(realpath "${1:?supply the research cellc executable}")
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR NOSTR_ORIGIN_RESEARCH
./scripts/prepare.sh
cargo run --locked
cmp docs/compiler.json target/compiler.json
cargo build --locked --example cellc
(
  cd "$lab"
  if ../../target/debug/examples/cellc build --production --locked --entry-action verify >../../target/origin-baseline.log 2>&1; then
    echo "Expected the archived V2420 refusal" >&2
    exit 1
  fi
  grep -Fq 'runtime:__ckb_exec_cell_dep_u8_args: V2420' ../../target/origin-baseline.log
  grep -Fq 'write without private stack provenance at 0x10d20' ../../target/origin-baseline.log
  "$candidate" build --production --locked --entry-action verify
  "$candidate" verify-artifact build/main.elf --production --artifact-assurance independent --verify-sources --json \
    >../../target/origin-verification.json
  sha256sum --check artifact.sha256
)
NOSTR_ORIGIN_RESEARCH=1 cargo test --locked --test pair -- --test-threads=1
cmp "$lab/results.json" target/results-origin.json

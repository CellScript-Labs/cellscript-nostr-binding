#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
./scripts/prepare.sh --node
./scripts/check.sh
if [[ -z ${CKB_BIN:-} ]]; then
  (export CARGO_TARGET_DIR="$PWD/target/ckb-host"; cd .deps/ckb && cargo +1.95.0 build --locked --bin ckb)
  CKB_BIN="$PWD/target/ckb-host/debug/ckb"
fi
export CKB_BIN
RUN_DIR=$(mktemp -d "$PWD/target/devnet.XXXXXXXX")
export RUN_DIR
trap 'if [[ -d "$RUN_DIR/ckb-node" ]]; then rm -r -- "$RUN_DIR/ckb-node"; fi' EXIT
printf 'Local evidence directory %s\n' "$RUN_DIR"
cargo run --locked --manifest-path node/Cargo.toml
cargo test --locked --manifest-path node/Cargo.toml -- --nocapture | tee "$RUN_DIR/replay.log"
grep -Fq 'test result: ok. 1 passed;' "$RUN_DIR/replay.log"

#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
stage=$(mktemp -d "$PWD/target/upstream.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C .deps/upstream archive "$(cat upstream.rev)" tests | tar -x -C "$stage"
mkdir -p "$stage/build/release"
cp target/reference/nostr-{lock,binding} "$stage/build/release/"
export CARGO_TARGET_DIR="$PWD/target/upstream-host"
cargo +1.97.1 test --locked --manifest-path "$stage/tests/Cargo.toml" --lib -- --test-threads=1 | tee target/upstream.log
grep -Fq 'test result: ok. 36 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out' target/upstream.log
grep '^test tests_' target/upstream.log | LC_ALL=C sort >target/upstream.txt
cmp docs/upstream.txt target/upstream.txt

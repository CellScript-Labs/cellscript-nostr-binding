#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
: "${CELLC:?use the absolute path to cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
case "${1:-}" in
  '') (cd "$lab" && sha256sum --check receipts.sha256) ;;
  --fresh) : "${CKB_BIN:?supply the absolute path to the local node built at node/ckb.rev}"
    [[ "$CKB_BIN" = /* && -x "$CKB_BIN" ]] ;;
  *) echo 'usage: replay.sh [--fresh]' >&2; exit 2 ;;
esac
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/checked-v17.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
"$repo/scripts/study-deps.sh" "$repo"
test "$(git -C .deps/cellscript rev-parse HEAD)" = "$(cat compiler.rev)"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/checked-v17-cargo"}
export ARTIFACT_DIR="$stage/target/compiled"
mkdir -p target
args=()
mkdir "$stage/application"
git -C "$repo" archive "$(cat "$lab/translation.rev")" | tar -xf - -C "$stage/application"
node "$lab/check.mjs" "$CELLC" "$stage/application" "$ARTIFACT_DIR"
cp "$lab/entries.json" target/verified-entries.json
mkdir -p target/artifacts
mkdir -p "target/reference"
cp "${REFERENCE_DIR:-$repo/target}/reference/nostr-lock" "target/reference/nostr-lock"
mkdir -p "target/reference"
cp "${REFERENCE_DIR:-$repo/target}/reference/nostr-binding" "target/reference/nostr-binding"
cp "$ARTIFACT_DIR/binding-verify.elf" "target/artifacts/binding.elf"
cp "$ARTIFACT_DIR/lock-authorize.elf" "target/artifacts/lock.elf"
node - <<'JS'
const info = require('./docs/compiler.json');
for (const row of require('./target/verified-entries.json')) {
  info[row.entry.split('-')[0]].program.elf_sha256 = row.elf;
}
require('node:fs').writeFileSync('docs/compiler.json', JSON.stringify(info));
JS
sha256sum --check "$lab/programs.sha256"
if [[ ${1:-} == --fresh ]]; then
  test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)"
  RUN_DIR=$(mktemp -d "$repo/target/v17-receipts.XXXXXXXX")
  export RUN_DIR
  printf 'Disposable private chain and receipts in %s\n' "$RUN_DIR"
  cargo run --locked --manifest-path node/Cargo.toml -- "${args[@]}"
else
  export RUN_DIR="$stage/receipts"
  mkdir "$RUN_DIR"
  cp "$lab/receipts/"*.json "$RUN_DIR/"
fi
CHECK_FRESH_NODE="${1:-}" node --input-type=module <<'JS'
import {strict as assert} from 'node:assert';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
const read = p => readFileSync(p, 'utf8');
for (const file of ['signed.json']) {
  const report = JSON.parse(read(process.env.RUN_DIR + '/' + file));
  assert.equal(report.revision, read('node/ckb.rev').trim());
  const sha = process.env.CHECK_FRESH_NODE
    ? createHash('sha256').update(readFileSync(process.env.CKB_BIN)).digest('hex')
    : '4920513cd602d55393c860a20502a1b20b472a8d5b81d06f63579933585c21bb';
  assert.equal(report.binary_sha256, '0x' + sha);
}
JS
cargo test --locked --manifest-path node/Cargo.toml receipts::replay_signed -- --exact | tee replay.log
grep -Fq 'test result: ok. 1 passed; 0 failed;' replay.log

# Origin hash before EXEC

The [additional Type](src/main.cell) computes the 52-byte origin preimage
directly in CellScript. It finds the matching absolute output using the
current full Script hash, packs the first CellInput with its Since and
appends the u64 little-endian output index. The 32-byte CKB hash must equal
the final half of the Type arguments. Valid mint still invokes the complete
original verifier, including its own origin check. Transfer and destruction
stay independent.

The [public](../../compiler.rev) and [admission](../admission/compiler.rev)
pins both refuse this package with [V2420](../../CELLSCRIPT_FEEDBACK.md).
The [experimental compiler at 61524266](compiler.rev) checks all four independent artifact layers,
including typed semantics and source identity. Its production build emits
29 ProofPlan records, of which one is trusted external. The [ELF digest](artifact.sha256)
is mandatory. The compiled program is 15,496 bytes against 3,360 for the
ordinary Type. It has a new Script identity. The [signed node archive](../../docs/SIGNED.md)
and dual-mode materializations use the public Type exclusively.

| Type group | Original | Public | Origin precheck |
| --- | ---: | ---: | ---: |
| Mint | 4,082,439 | 4,166,235 | 4,184,807 |
| Mint, output index one | 4,083,451 | 4,167,247 | 4,186,412 |
| Wrong origin | 72,632 | 156,428 | 22,137 |
| Transfer | 60,658 | 4,197 | 7,266 |
| Burn | 60,658 | 3,658 | 6,727 |

[The same CKB-VM suite](results.json) checks 35 verdict pairs, eight
mixed runs and two missing-verifier controls. All verdicts agree. The
wrong origin exits 60 without EXEC, reducing the number of delegated
groups from 29 to 28 of 39. All ten accepted groups retain their previous
dependency behavior. The first generation uses 3,712 bytes of observed
stack on mint and 3,360 on transfer and burn, touching 24,576 guest
bytes each. The new check improves early rejection and increases the
cost of successful operations in this sample.

## Reproduce

From the repository root, fetch [public commit 61524266](https://github.com/CellScript-Labs/CellScript/commit/615242669ab22d2dd76ed0654eb7f35fdc7acefd)
by its full hash. The preparation script places the [pinned Rust
SDK](../admission/sdk.rev) beside the detached compiler checkout.
The baseline scripts remain independent of this experiment.

```sh
./scripts/prepare.sh --sdk
pin=$(cat research/type-id-exec/compiler.rev)
compiler="$PWD/.deps/CellScript-$pin"
git init --quiet "$compiler"
git -C "$compiler" fetch --depth=1 --no-tags https://github.com/CellScript-Labs/CellScript.git "$pin"
git -C "$compiler" checkout --quiet --detach "$pin"
test "$(git -C "$compiler" rev-parse HEAD)" = "$pin"
(
  cd "$compiler"
  unset CARGO_TARGET_DIR
  CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p cellscript --bin cellc
)
./research/type-id-exec/replay.sh "$compiler/target/debug/cellc"
```

The script verifies the archived refusal, checks the production artifact
and original source files, enforces the ELF digest and runs the differential
suite against the immutable snapshot. Generated files live under
`research/type-id-exec/build/` and `target/`. No experimental ELF enters
the public suite or the node archive.

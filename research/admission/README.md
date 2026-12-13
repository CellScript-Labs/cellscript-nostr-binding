# Two assurance modes on the same signed transactions

## 0.40 signed replay

[Compiler b52e7e278](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a) replaces [the earlier study pin](https://github.com/CellScript-Labs/CellScript/commit/c4a998a866828cec0de1178e6cda8c3317b345a0) for this replay. Both programs retain their deployed identities. Nine signed transactions reproduce exactly in each mode. Three upstream-only transactions still reject the empty artifact list. The regenerated ledger differs only in its compiler revision. The signed archive and the original translation pin stay fixed. The signed-admission CI job fetches the two pinned dependencies and runs the full replay.

## Scope

[Evidence](evidence.json) binds the [signed archive](../../docs/signed.json),
[compiler b52e7e27](compiler.rev), [SDK 1fbf3d4c](sdk.rev) and both source
files. The research compiler produces the same ELF bytes as the
[public compiler](../../compiler.rev). One actual deployment therefore
serves both checks. Each mode generates TypeScript builder manifests
for a Lock with no actions and a Type with one action.

Developer admission checks ordinary compiled source. Architect admission
uses the independent ELF checker with metadata, a lowering record and
a source map. Both compile from the locked packages at the disposable
chain's actual genesis. The [harness](src/main.rs) requires zero strict
ProofPlan issues, a trusted obligation in each program and a dynamic
`CellDep#$found` for each EXEC. The research compiler emits 19 Lock and
17 Type records. The change in granularity leaves executable bytes intact.

Each Recipe binds the actual input and output at index zero, including
exact capacity, data, Script identities and commitments. Mint selects the
output Type. Transfer selects the input Type and binds both sides of that
group. Burn selects the input Type alone. The input Lock can share the
same physical Cell. A signed mint supplies the original JSON bytes and
independent field commitments for `lock` and `output_type`. The external
signer constructs that transcript. The SDK checks a completed transaction.

| Trial | Native groups per transaction | Developer and Architect |
| --- | ---: | --- |
| Original | 0 | Three committed transactions reject the empty artifact list |
| CellScript | 2 | Three exact signed transactions per mode |
| CellScript Lock | 1 | Three exact signed transactions per mode |
| CellScript Type | 1 | Three exact signed transactions per mode |

Materializers must reproduce the packed Molecule bytes, transaction hash,
network, fee, selected Script group indexes and each assurance label.
Controls change Recipe arguments, mix assurance evidence, swap dependency
order and independently corrupt the two witness field commitments.
External code and event-signature validity require [separate VM checks](../../docs/SIGNED.md).

## Reproduce

From the repository root, fetch [public commit b52e7e27](https://github.com/CellScript-Labs/CellScript/commit/b52e7e27804424cbd42f3ed31f51051c5a4ad73a)
by its full hash. The detached checkout is independent of the current
branch tip. The replay script fetches the pinned Rust SDK. To reuse
a local SDK checkout containing the exact revision, pass its path as
the second argument.

```sh
pin=$(cat research/admission/compiler.rev)
compiler="$PWD/.deps/CellScript-$pin"
git init --quiet "$compiler"
git -C "$compiler" fetch --depth=1 --no-tags https://github.com/CellScript-Labs/CellScript.git "$pin"
git -C "$compiler" checkout --quiet --detach "$pin"
test "$(git -C "$compiler" rev-parse HEAD)" = "$pin"
./research/admission/replay.sh "$compiler"
```

The runner first verifies the ordinary public suite. It extracts both
research revisions with Git archive into `target/admission-deps`, compares
any existing extraction, compiles the SDK generator and checks the frozen
evidence. Inspect full input bundles and generated manifests under
`target/admission-review`. The signed-admission job runs this compiler in CI.

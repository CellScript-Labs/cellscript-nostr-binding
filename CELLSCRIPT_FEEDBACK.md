# CellScript feedback register

## Authoring v16 · Migration evidence

All 2 selected entries retained their ELF and EffectFacts digests. Rebuild the package interface, typed evidence and scheduling sidecars together. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

The [ordinary compiler](compiler.rev), [admission](research/admission/compiler.rev)
and [origin check](research/type-id-exec/compiler.rev) use `f3cf04f7`. Both programs
now pass only the dependency selector and expected hash to
`ckb::trusted_exec_cell_dep_no_args`. Both ELF digests, EffectFacts,
ProofPlan digests and the complete paired VM results match the explicit
zero-count form. The signed chain uses fresh keys and transactions.
The observations below refer to the [exact packages and measurements](docs/VERIFICATION.md).

## NB-01 · High · Packed hashing followed by trusted EXEC

**Reproduce** with [this origin-hash package](research/type-id-exec/src/main.cell).
The source uses a packed value containing Since, transaction hash,
previous output index and new output index. It hashes the packed value,
checks all 32 bytes and invokes the trusted verifier.

```sh
./scripts/prepare.sh
cargo build --locked --example cellc
cd research/type-id-exec
../../target/debug/examples/cellc build --locked --entry-action verify --production
```

Earlier builds at `1f465296` and `c4a998a8` stopped at E2400, V2420, `runtime:__ckb_exec_cell_dep_u8_args`,
`write without private stack provenance at 0x10d20`. Removing the local
origin operation allows the ordinary binding to compile with the same
adapter. The expected behavior is independent checking of every private
stack and argument write, including valid temporary verifier arguments
in programs with packed values. A related hex4 SPAWN/WAIT probe also hit
V2420, at 0x10d88. The ordinary program retains complete upstream mint
verification. The [separate compiler experiment](research/type-id-exec/README.md)
records successful independent verification and differential VM results.
No artifact check was disabled.

## NB-02 · High · Dynamic dependency provenance

In either [ordinary program](docs/compiler.json), inspect the EXEC
ProofPlan feature. The source searches all CellDeps and passes `found`.
The actual signed CellScript mint places the two trusted dependencies
at 2 and 3. The old metadata labeled each execution
`exec-process-replacement:CellDep#0`. Both current inventories track
`CellDep#$found`. The [runner](research/admission/src/main.rs) checks
this dynamic identity and byte-identical ELF output.
Keep this real two-verifier case as a regression for metadata consumers.
The VM still checks the actual data hash.

## NB-03 · Medium · Suggested temporal migration

The earlier W3012 suggestion tried to access a field on an untyped
source position. The origin check keeps `ckb::input_since_at(input)`
and now passes the production build and independent source check. [Proxy Locks](https://github.com/CellScript-Labs/cellscript-proxy-locks/blob/main/CELLSCRIPT_FEEDBACK.md)
reports the same issue for a group view.

## NB-04 · Medium · Error identity and execution order

The [public differential matrix](docs/results.json) reports 15 → 5 for
`Key/Short` and 22 → 5 for `Work/NonemptyKey`. Both are early boolean
Lock checks. The other 24 rejection pairs match. Preserve fail-closed
behavior by default. An opt-in [Failure ABI](https://github.com/CellScript-Labs/CellScript/issues/143)
could support upstream client diagnostics with explicit precedence.
The nonempty-key check happens earlier in this source than in the
original, so numeric mappings alone cannot guarantee every combined error.

## NB-05 · Medium · Witness transport and transcript coverage

[Shared signed fields](docs/SIGNED.md) round-trip in both f3cf04f7
modes. Altering one byte of the sibling event after signing the Lock
rejects at 11. `Key/Extra` accepts a raw 4,097-byte extra witness and
`Key/StaleExtra` rejects a changed byte. These VM cases lie outside the
structured two-field admission experiment. The SDK should preserve
opaque extra positions, the entire sibling field and exact lengths.
[Witness composition](https://github.com/CellScript-Labs/CellScript/issues/144)
and [signing transcripts](https://github.com/CellScript-Labs/CellScript/issues/145)
can expose explicit read and signature coverage without requiring an
entry envelope. Group the signed bytes according to the relevant Lock.
The generated Lock builder reports zero actions and carries Lock metadata.
Explicitly reporting Lock counts would improve discoverability. The
fixture signer still owns event encoding, message construction and keys.

## NB-06 · Low · External-only admission boundary

[All three original-only transactions](research/admission/evidence.json)
commit in CKB. Both f3cf04f7 modes reject an empty artifact inventory.
Expose this boundary to callers before attempting admission. A transport
or replay operation should preserve already signed external bytes with
their own evidence level. Keep checked composition conditional on actual
verified artifacts. The nine mixed or native transactions materialize
exactly in each mode.

## NB-07 · Medium · Full verifier overhead and origin extraction

[Group measurements](docs/VERIFICATION.md) show key authorization adding
83,408 cycles and mint adding 83,796 against the archive. The entire
202,504-byte Lock and 200,688-byte Type remain dependencies on those
paths. The origin variant checks the packed ID earlier and alone rejects
a mismatched origin in 22,137 cycles. Its ELF grows by 12,136 bytes and
its transfer adds 3,069 cycles over the public binding. Evaluate generic
bounded Script slices and path-sensitive frame allocation. A narrower
trusted primitive would need a reviewed event and signing interface.
Small front-end ELF sizes cannot establish zero abstraction cost.

## Earlier 0.40 signed replay · b52e7e278 · Verified scope

Run the [signed study](research/admission/) with the pinned compiler and SDK. Both programs retain their deployed identities. Nine signed transactions reproduce exactly in each mode. Three upstream-only transactions still reject the empty artifact list. The regenerated ledger differs only in its compiler revision. This result covers completed transactions. It leaves automatic signing and untested compositions open.

## Frozen source and SDK replay at 48f9aa41b

The [dual-mode replay](research/dual-sdk/) fixes each package to
the same source closure as the signed artifact. A lock for the earlier
source failed with E2610. Regenerating the dependency-free locks once
and verifying the resulting ELF and metadata in both modes allows
reproduction without changing the earlier evidence.

# Signed Nostr transactions

The [receipt](signed.json) records a local
[CKB 0.207.0 node](https://github.com/nervosnetwork/ckb/tree/f7fa4436737756f97a24e254f22c13a36316ecea),
its exact binary digest, revision and integration genesis. The [runner](../node/src/main.rs)
starts a disposable chain without a remote RPC option. The fixture genesis
Lock funds a deployment with four Data2 code Cells at indexes 0–3 in the
order original Lock, original Type, CellScript Lock, CellScript Type.
The same transaction funds four 600 CKB wallets. Each uses a Nostr Lock
with difficulty zero and the first of two fresh public keys.

## Lifecycle and shared witness

One transaction spends each funded wallet to create a 599 CKB binding.
The signing helper builds a kind-zero event with the origin hash in
`ckb_global_unique_id`, signs its SHA-256 event ID and places the event
in `WitnessArgs.output_type`. The Type arguments contain the event ID and
the origin. The Lock signs a separate kind-23334 authorization event.
The only physical witness is 1,041 bytes and carries both events.

The [signing code](../shared/events.rs) uses the CKB transaction hash,
followed by the little-endian u64 length and serialized bytes of each
covered witness with the first Lock field zeroed at its exact length.
The output event must already be present when signing the Lock.
The resulting CKB digest appears in the `ckb_sighash_all` tag. The signer
uses BIP340 over each event ID. The paired fixtures also cover a second
group-input witness and a 4,097-byte extra raw witness, including stale
mutations. The node transactions each have one input.

The original owner then signs a transfer to the second key. The 598 CKB
successor retains the complete Type and changes data and Lock arguments.
The recipient signs a burn, leaving an untyped 597 CKB output. Transfer
and burn have a single 592-byte witness without the output event. Every
step pays one CKB and commits through normal transaction submission.

| Lock | Type | Mint cycles | Transfer cycles | Burn cycles |
| --- | --- | ---: | ---: | ---: |
| Original | Original | 8,268,398 | 4,230,483 | 4,230,564 |
| CellScript | CellScript | 8,464,223 | 4,265,449 | 4,264,750 |
| CellScript | Original | 8,356,514 | 4,318,187 | 4,318,575 |
| Original | CellScript | 8,374,166 | 4,177,066 | 4,176,111 |

These are whole-transaction costs for this archive. Each successful
CellScript Lock still invokes its legacy program. Each CellScript mint
also invokes its legacy Type. The transfer and burn paths under the new
Type omit the original Type dependency. Six direct original Locks and
six direct original Types run across the 12 transactions. Of 12
CellScript groups, eight execute an additional original program and
four finish entirely inside the CellScript Type.

## Negative controls and replay

Before each mint, dry-run must reject an invalid Lock signature at 18,
an invalid mint signature at 50 and a stale sibling field at 11.
The last mutation appends whitespace to the event bytes after the Lock
signature, preserving JSON meaning and changing the signed bytes. Two
new Lock trials omit the Lock verifier and two new Type trials omit the
mint verifier. These four omissions reject at 5. Before each burn, the former owner signs the exact transaction again with
the original private key. All four signatures are valid for that key,
yet the new Lock rejects the former owner at 26. The runner checks source,
code hash and exit for every rejection. None of those 20 controls is
submitted for inclusion.

[Replay](../node/src/receipts.rs) rebuilds the pinned genesis, restores
the four code outputs by their digests and checks the deployment and all
12 committed transactions against their block transaction roots. It checks
the expected bodies, both keys, event IDs, origin tags, each signature,
group exits and VM cycle totals. Seven archive mutations must fail. This
local evidence omits the complete block history and funding ancestry.

```sh
./scripts/replay-signed.sh
CKB_BIN=/absolute/path/to/ckb ./scripts/node.sh
```

The second command checks the version prefix and stores fresh evidence
in a new `target/devnet.*/` directory. Signed hashes, keys, block heights
and some cycle counts can change. Reproduction does not contact mainnet.

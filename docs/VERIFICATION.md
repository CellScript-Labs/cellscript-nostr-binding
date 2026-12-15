# Business rules and measured boundaries

## Reference

The [public build](compiler.json) binds two upstream deployment recipes,
their Type IDs, raw transaction hashes, occupied capacities, SHA-256 and
CKB data hashes. [Extraction](../src/main.rs) uses the January 2026
mainnet archives under `deployment/mainnet` in the [fixed upstream tree](https://github.com/nervosnetwork/nostr-binding/tree/eef134e0a09dd07ccc367eb4eca84c1a5a73fb8b).
It compares their first code outputs with the published checksum file and
the latest migrations. The original [36 tests](upstream.txt) run on these
binaries in a disposable copy of the upstream test crate. They cover the
original interface. The new programs require additional dependencies on
paths using EXEC, so their evidence comes from the separate paired tests.

## Spending and binding

The Lock accepts exactly 21 bytes of arguments. Difficulty zero selects
the 20-byte CKB hash prefix of an x-only public key and requires a valid
BIP340 signature. Positive difficulty requires 20 zero bytes. The original
proof-of-work branch checks the nonce tag, target and event ID leading
zeros and omits key-signature verification. Both branches bind a Nostr
event ID, kind 23334, exact content and transaction digest. The new
[Lock](../lock/src/main.cell) checks argument length, the full WitnessArgs layout,
the presence of the seal and the data hash of the dependency. It delegates
the **entire original Lock** for the remaining checks. Nonce validation precedes the zero-key rule in that verifier.

The [Type](../binding/src/main.cell) requires exactly 64 bytes of arguments.
The first half is the event ID and the second half is the origin hash.
Each complete Type Script group has at most one input and one output.

- With no group input, the first group output's `WitnessArgs.output_type`
  supplies the event. CellScript checks the origin before the witness table and requires a present output field. The **entire original Type** rechecks the group and
  compares the origin to the CKB BLAKE2b digest of the first packed
  CellInput followed by the absolute output index as eight little-endian
  bytes. It also checks the event ID, `ckb_global_unique_id` tag and
  BIP340 signature. The [origin study](../research/type-id-exec/README.md) preceded this default.
- With one group input, the Type permits one successor or no successor.
  The new Type completes this path independently without an event or
  verifier CellDep. The spending Lock still applies. Ownership, payload
  and capacity can change. A different Type Script belongs to a separate
  group and must meet its own creation rules.

EXEC runs after a search by immutable CKB data hash, with a second hash
check in the trusted adapter. The zero-argument call passes no argv values.
Successful EXEC replaces the running VM.
Missing dependencies, hash mismatches and unexpected returns reject.
The deployment recipes identify code by Type ID. These experiments use
immutable Data2 lookup and the archived bytes. Spending an existing Cell
requires its actual Script. The tests make no claim that a deployment
OutPoint remains live on a public chain.

## Comparison design

[The paired suite](../tests/pair.rs) uses ckb-testtool 1.1.1, CKB-VM
0.24.14, VM version 2, deterministic Cells and a 100,000,000-cycle limit.
Scripts use the same hash type and each side signs its own transaction
after resolving Script and dependency identities. Key material in these
fixtures is public test data. Type-only tests use a fixture Lock. The
[disposable node](SIGNED.md) exercises actual signing instead.

[All 44 pairs](results.json) agree on 9 accepts, 35 rejects and every
numeric group exit. Short Lock arguments return 15 and a nonempty work
key returns 22. When both the nonce target and key are wrong, 23 comes
first. Wrong origin precedes a malformed witness at 60. Missing slots,
absent fields, empty payloads and malformed siblings have distinct results.
Four shared cases also run in both mixed combinations. Two controls omit
the respective verifier. These ten extra executions are excluded below.

## Runtime and deployment costs

Each sum / peak is over transactions. We execute both groups separately
even on rejects, so paired group cycles may include work after the first
rejection. Stack and touched pages take the highest individual VM generation.
Each side signs its own transaction. Signature and transaction hashes
change when the script identity or dependency list changes.

| Arm | Outcome | Pairs | Group cycles | Tx B | Packed witness B | Payload B | Instructions | ECALL | Stack B | Touched B |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| rust | Accept | 9 | 29,438,417 / 8,267,529 | 11,538 / 4,949 | 8,592 / 4,709 | 8,460 / 4,689 | 14,446,399 / 4,069,537 | 141 / 31 | 14,960 | 1,667,072 |
| cellscript | Accept | 9 | 30,081,249 / 8,462,042 | 11,834 / 4,986 | 8,592 / 4,709 | 8,460 / 4,689 | 14,473,355 / 4,080,287 | 278 / 71 | 14,960 | 1,667,072 |
| rust | Reject | 35 | 33,151,244 / 8,266,050 | 30,689 / 4,949 | 18,970 / 4,709 | 18,542 / 4,689 | 15,649,229 / 4,069,536 | 387 / 29 | 14,960 | 1,667,072 |
| cellscript | Reject | 35 | 34,327,015 / 8,459,356 | 31,947 / 4,986 | 18,970 / 4,709 | 18,542 / 4,689 | 15,666,587 / 4,079,361 | 791 / 69 | 14,960 | 1,667,072 |
| rust | All | 44 | 62,589,661 / 8,267,529 | 42,227 / 4,949 | 27,562 / 4,709 | 27,002 / 4,689 | 30,095,628 / 4,069,537 | 528 / 31 | 14,960 | 1,667,072 |
| cellscript | All | 44 | 64,408,264 / 8,462,042 | 43,781 / 4,986 | 27,562 / 4,709 | 27,002 / 4,689 | 30,139,942 / 4,080,287 | 1,069 / 71 | 14,960 | 1,667,072 |

The two upstream ELFs occupy 202,504 and 200,688 bytes. The additional
Lock and Type occupy 5,312 and 16,184 bytes. Deployment requires all
four programs when mint and authorization are enabled. Of 48 translated
groups, 18 finish locally and 30 execute the pinned verifier. This
includes 8 external calls across the 10 groups in successful transactions.
The [signed archive](SIGNED.md) records full transaction costs separately.

## Compiler assertions

The public build compares the ELF, metadata, lowering record and source
map with the independent checker. Strict ProofPlan reports zero issues
for 30 Lock and 43 Type records. Each includes one trusted external
obligation with `compiler_proves_internal_semantics=false`. EffectFacts
describe direct context reads and EXEC, with no inferred lifecycle
operations. External event processing stays outside that model. The
[research admission](../research/admission/README.md) also checks dynamic
CellDep provenance. No artifact check, finite sample or signed test
establishes full protocol equivalence.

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
[Lock](../lock/src/main.cell) checks argument length, the zero-key rule,
the first witness size and the data hash of the dependency. It delegates
the **entire original Lock** for the remaining checks.

The [Type](../binding/src/main.cell) requires exactly 64 bytes of arguments.
The first half is the event ID and the second half is the origin hash.
Each complete Type Script group has at most one input and one output.

- With no group input, the first group output's `WitnessArgs.output_type`
  supplies the event. The **entire original Type** rechecks the group and
  compares the origin to the CKB BLAKE2b digest of the first packed
  CellInput followed by the absolute output index as eight little-endian
  bytes. It also checks the event ID, `ckb_global_unique_id` tag and
  BIP340 signature. The [experimental variant](../research/type-id-exec/README.md)
  adds an independent on-chain origin test.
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

[All 35 pairs](results.json) agree on 9 accepts and 26 rejects. They cover
key and work authorization, exact lengths, malformed signatures, stale
messages, nonzero Since, output offset one, duplicate inputs and outputs,
transfer, destruction and a shared witness. `Key/Short` exits 15 versus 5
and `Work/NonemptyKey` exits 22 versus 5. Four shared-witness cases also
run in both mixed combinations. Two independent missing-verifier cases
reject. The base comparison excludes those ten extra executions.

All groups are measured separately, including the second group in a
rejected transaction even if normal verification would stop at the first.
The paired sample contains 39 groups per side. The original side runs 39
original programs directly. The CellScript side runs **29 full original
programs** via EXEC. Ten groups end in CellScript. Of the ten groups in
accepted CellScript transactions, eight require EXEC and two finish
independently. The suite asserts generation number and ELF digest for each
VM. These counts measure dependence in this sample only.

## Runtime and deployment costs

One row per successful fixture group. Each cycles measurement from the
authoritative group verifier must match the independent stepped execution,
including the exit code. Stack is observed stack-pointer depth in bytes.
Guest memory is the number of touched guest pages converted to bytes.
The table reports the maximum per generation for each side. EXEC replaces
the process, so the two generations are never summed. These memory
observations exclude host memory and give no static worst-case bound.

| Group | Original cycles | New cycles | Stack, old → new | Guest bytes, old → new |
| --- | ---: | ---: | ---: | ---: |
| Key | 4,169,815 | 4,253,223 | 14,688 → 14,688 | 1,667,072 → 1,667,072 |
| Work | 274,817 | 359,911 | 3,488 → 3,488 | 1,654,784 → 1,654,784 |
| Mint | 4,082,439 | 4,166,235 | 14,960 → 14,960 | 1,662,976 → 1,662,976 |
| Transfer | 60,658 | 4,197 | 2,736 → 1,552 | 1,650,688 → 12,288 |
| Burn | 60,658 | 3,658 | 2,736 → 1,552 | 1,650,688 → 12,288 |

The combined valid transaction takes 8,267,529 cycles with both original
programs and 8,437,836 with both CellScript programs. The mixed variants
take 8,352,012 with a new Lock and 8,352,059 with a new Type. Different
transaction hashes and signatures make the measured differences specific
to the fixture. Transfer and burn reduce Type cycles by 93.1% and 94.0%.

| Program | Original ELF | New ELF | Archived occupied CKB | Local new occupied CKB |
| --- | ---: | ---: | ---: | ---: |
| Lock | 202,504 | 4,536 | 202,630 | 4,577 |
| Type | 200,688 | 3,360 | 200,814 | 3,401 |

The archive's overhead is 126 bytes. The local code outputs use an empty
data-hash Lock argument and no Type, with 8 capacity bytes and 33 Lock
bytes. They fund ELF length plus 100 CKB each, leaving 59 CKB spare.
A fresh deployment of all four programs requires 411,252 occupied CKB
under that local layout. Retaining the original verifiers costs 403,274
of those CKB if they cannot be reused. Only the two new programs total
7,896 ELF bytes. Runtime and deployment overhead remain for signed paths.

The two new source files contain 29 and 34 physical lines. The two upstream
script directories contain 305 and 194 lines of Rust, excluding shared
Nostr utilities. EXEC retains that upstream implementation and its parser.
The smaller local source count reflects the delegated work. Review scope
includes both codebases, dependency management and the signing harness.

## Compiler assertions

The public build compares the ELF, metadata, lowering record and source
map with the independent checker. Strict ProofPlan reports zero issues
for 19 Lock and 17 Type records. Each includes one trusted external
obligation with `compiler_proves_internal_semantics=false`. EffectFacts
describe direct context reads and EXEC, with no inferred lifecycle
operations. External event processing stays outside that model. The
[research admission](../research/admission/README.md) also checks dynamic
CellDep provenance. No artifact check, finite sample or signed test
establishes full protocol equivalence.

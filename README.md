# Nostr Binding in CellScript

[Signed replay on 0.40](research/checked-v17/) covers 2 entries and 36 proof records in each admission mode. Both modes passed 13 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

An independent Grand Translation research project based on
[nervosnetwork/nostr-binding at eef134e](https://github.com/nervosnetwork/nostr-binding/tree/eef134e0a09dd07ccc367eb4eca84c1a5a73fb8b).
The upstream history credits RetricSu, xjd, Hanssen0, joii2020, quake and
zhixian. The root package declares MIT. See [attribution and scope](NOTICE.md).
New work here is [MIT](LICENSE).

**Translation status.** CellScript implements the binding lifecycle.
Transfer and destruction run entirely in the new Type script. Valid Lock
authorization and mint still execute the complete original verifier after
local checks. Each requires a pinned code dependency. No production
equivalence or mainnet deployment is claimed.

## Maintainer Invitation

We invite the original authors and maintainers to claim this implementation,
contribute or take over its long-term maintenance. We would be happy to
arrange maintainer access, hand over responsibilities and, by mutual
agreement, transfer the repository with its history to your preferred GitHub
organisation. We can continue supporting the project through improvements
to CellScript, its compiler and developer tools. This independent project
implies no upstream endorsement or affiliation.

## What the experiments cover

- [Lock](lock/src/main.cell) checks the argument layout, proof-of-work key
  constraint, witness presence and verifier identity. [Binding](binding/src/main.cell)
  enforces exact arguments and group cardinality, and delegates event
  validation on creation. Both programs use `ckb::trusted_exec_cell_dep_no_args`.
  The upstream verifier reads the transaction directly.
- [36 original tests](docs/upstream.txt) pass on the two archived binaries.
  [35 paired CKB-VM cases](docs/VERIFICATION.md) agree on acceptance, including
  26 rejections. Two Lock rejection codes differ. Eight extra mixed runs and
  two missing-verifier controls exercise the trust boundary.
- [12 signed transactions](docs/SIGNED.md) committed on a disposable CKB node.
  Four original and translated combinations each mint, transfer to a second
  key and burn. The node rejected 20 negative controls in dry-run.
- [Developer and Architect](research/admission/README.md) reproduce all nine
  signed transactions containing CellScript groups, byte for byte.
  The three original-only controls remain outside ProtocolBundle admission.
- [Compiler feedback](CELLSCRIPT_FEEDBACK.md) records the checked
  [origin-hash experiment](research/type-id-exec/README.md), dynamic
  dependencies, witness constraints and compatibility costs.

## Reproduce

Use Linux with Git, Bash, GNU coreutils, tar, a C/C++ build toolchain,
Clang, pkg-config, rustup and the pinned Rust toolchain. The scripts verify
clean dependency revisions under `.deps/` and build under ignored targets.
Initial setup needs access to source and package registries.

```sh
./scripts/check.sh
./scripts/replay-signed.sh
CKB_BIN=/absolute/path/to/ckb ./scripts/node.sh
```

The first command builds the two programs with the [public compiler](compiler.rev),
checks artifacts, runs the upstream tests and reproduces the VM snapshot.
The second includes the first and verifies the signed archive offline after
dependency setup. The last starts a fresh local node at [this revision](node/ckb.rev).
It can build CKB if the path is omitted and Rust 1.95.0 is installed.
Run `./research/admission/replay.sh` with Node.js 22.18.0 for the
[SDK checks](research/admission/README.md#reproduce). Run
`./research/type-id-exec/replay.sh` for the separate [origin precheck](research/type-id-exec/README.md#reproduce).
Both use the same compiler pin as the main programs.

Use these programs only in reviewed research environments. The trials use
Data2 Script identities. Existing Cells and clients still need their original
Scripts, signatures and deployment identities. Any production use requires
separate review and authorization.

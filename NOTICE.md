# Source and attribution

The original project is
[nervosnetwork/nostr-binding](https://github.com/nervosnetwork/nostr-binding/tree/eef134e0a09dd07ccc367eb4eca84c1a5a73fb8b).
The [pinned checkout](upstream.rev) includes 76 commits by RetricSu, xjd,
Hanssen0, joii2020, quake and zhixian. The upstream
[package manifest](https://github.com/nervosnetwork/nostr-binding/blob/eef134e0a09dd07ccc367eb4eca84c1a5a73fb8b/package.json)
declares MIT. The checkout contains no repository-level license file.
Upstream authors retain all rights in their work. The harness reads the
original deployments and runs the original tests from an unmodified,
separately obtained checkout. No upstream ELF or contract source is
distributed here. The fixture signer uses the upstream protocol's required
literal message, kind and tag names. Its test events and keys are local.

The April 2024 split at `adc6993` separated spending and ownership from
the Type. The June implementations at `f7a0803` and `2e102d2` and tests at
`14b26ce` supply the rules studied here. The project deployed mainnet
Scripts at `e52e61e`, corrected multiple-input witness handling in its
client at `30937d4` and updated multisig deployments at `eea766a`. The
[archival check](tests/pair.rs) binds the latest transactions, compares
the previous recipes and verifies that the code and Type identities
survived the change in OutPoints.

New implementation, documentation, harness and tests are copyright
(c) 2026 CellScript Grand Translation Programme contributors under
[MIT](LICENSE). The harness adapts MIT utilities from
[Proxy Locks](https://github.com/CellScript-Labs/cellscript-proxy-locks)
and [iCKB](https://github.com/CellScript-Labs/cellscript-ickb).
[CellScript](https://github.com/CellScript-Labs/CellScript/tree/1f465296582894c0269e890a6fd05c8f9fc1e1b8)
provides the compiler, artifact checker, trace and node helpers.
Dependencies retain their own terms.

Keep previous Git history and evidence when changing a pin. Review both
the old and proposed verifier hashes, re-sign fresh transactions for any
new Script identity and rerun the full archive checks. A new deployment
cannot release assets held under an existing Lock or change the identity
of a live binding. Any maintenance transfer requires mutual approval.

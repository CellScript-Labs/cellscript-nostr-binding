// SPDX-License-Identifier: MIT
//! Execute native and archived groups with real BIP340 signatures.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
#[path = "../shared/events.rs"]
mod events;
use cellscript::ckb_blake2b256 as blake;
use cellscript_nostr_binding::sha;
use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{ScriptHashType, TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use cost_measurement::{CycleObservation, measure_group};
use secp256k1::SecretKey;
use serde_json::{Value, json};
use std::fs;
const LIMIT: u64 = 100_000_000;
const UNIT: u64 = 100_000_000;
const HEIGHT: u64 = 5;
#[derive(Debug, Clone, Copy, PartialEq)]
enum Path {
    Key,
    Work,
    Mint,
    Both,
    Transfer,
    Burn,
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Change {
    None,
    KeyHash,
    BadSignature,
    InvalidFormat,
    InvalidMintFormat,
    CorruptSibling,
    Kind,
    Content,
    MissingSeal,
    Short,
    Extra,
    StaleExtra,
    Second,
    StaleSecond,
    WrongNonce,
    NonemptyKey,
    WrongNonceAndKey,
    NoSlot,
    BadTable,
    BadSibling,
    EmptyEvent,
    EmptyMint,
    OriginBeforeTable,
    WrongId,
    BadTag,
    BadMintSignature,
    WrongOrigin,
    ShortBinding,
    DuplicateIn,
    DuplicateOut,
    Offset,
    MissingMint,
    MissingVerifier,
}
use Change::*;
use Path::*;

fn event(key: &SecretKey, digest: &[u8], work: bool, c: Change) -> Value {
    let tag = json!(["ckb_sighash_all", hex::encode(digest)]);
    if work {
        for i in 0..4096 {
            let target = if matches!(c, WrongNonce | WrongNonceAndKey) { "4" } else { "3" };
            let value =
                events::event(key, events::KIND, json!([tag, ["nonce", format!("{i:04}"), target]]), events::CONTENT);
            if value["id"].as_str().unwrap().as_bytes()[0] <= b'1' {
                return value;
            }
        }
        panic!("fixture nonce search exhausted");
    }
    let mut result = match c {
        Kind => events::event(key, 1, json!([tag]), events::CONTENT),
        Content => events::event(key, events::KIND, json!([tag]), "different message"),
        _ => events::authorization(key, digest),
    };
    if c == BadSignature {
        result["sig"] = events::authorization(key, &[17; 32])["sig"].clone();
    } else if c == InvalidFormat {
        result["sig"] = json!("00".repeat(64));
    }
    result
}
fn witness(seal: Option<Vec<u8>>, binding: Option<Vec<u8>>) -> Vec<u8> {
    packed::WitnessArgs::new_builder()
        .lock(seal.map(Bytes::from).pack())
        .output_type(binding.map(Bytes::from).pack())
        .build()
        .as_slice()
        .to_vec()
}

struct Program {
    legacy: Bytes,
    native: Bytes,
}
impl Program {
    fn load(name: &str) -> Self {
        Self {
            legacy: fs::read(format!("target/reference/nostr-{name}")).unwrap().into(),
            native: fs::read(format!("target/artifacts/{name}.elf")).unwrap().into(),
        }
    }
    fn deploy(
        &self,
        ctx: &mut Context,
        native: bool,
        dependency: bool,
        args: Vec<u8>,
        deps: &mut Vec<packed::CellDep>,
    ) -> packed::Script {
        let point = if native {
            let child = ctx.deploy_cell(self.legacy.clone());
            if dependency {
                deps.push(packed::CellDep::new_builder().out_point(child).build());
            }
            ctx.deploy_cell(self.native.clone())
        } else {
            ctx.deploy_cell(self.legacy.clone())
        };
        ctx.build_script_with_hash_type(&point, ScriptHashType::Data2, args.into()).unwrap()
    }
}

fn cell(lock: &packed::Script, ty: Option<packed::Script>, amount: u64) -> packed::CellOutput {
    packed::CellOutput::new_builder().capacity(amount * UNIT).lock(lock.clone()).type_(ty.pack()).build()
}
fn group(ctx: &Context, tx: &TransactionView, script: &packed::Script, kind: ScriptGroupType) -> Value {
    let data = measure_group(ctx, tx, script, kind, LIMIT);
    let CycleObservation::Measured { cycles, exit_code } = data.observation else { panic!("{data:?}") };
    let mut record =
        json!({"group_cycles":cycles,"exit":exit_code,"script_hash":hex::encode(script.calc_script_hash().as_slice())});
    {
        let trace = cost_trace::measure(ctx, tx, script, kind, LIMIT);
        assert_eq!(trace.status, "measured", "{:?}", trace.unavailable_reason);
        assert_eq!(trace.stepped_cycles, Some(cycles));
        assert_eq!(trace.exit_code, Some(exit_code));
        record["generations"] = json!(
            trace
                .vms
                .iter()
                .map(|vm| {
                    assert_eq!(vm.vm_version, 2);
                    json!({"sha256":vm.program_sha256,"generation":vm.generation,"stack_bytes":vm.observed_stack_bytes,
                "touched_bytes":vm.touched_guest_page_bytes,
                "instructions":vm.instructions.values().sum::<u64>(),"ecalls":vm.syscalls.values().sum::<u64>()})
                })
                .collect::<Vec<_>>()
        );
    }
    record
}

fn run(path: Path, c: Change, lock_native: bool, type_native: bool, accept: bool) -> Value {
    let mut ctx = Context::new_with_deterministic_rng();
    ctx.set_capture_debug(true);
    let always = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let ordinary = ctx.build_script_with_hash_type(&always, ScriptHashType::Data2, Bytes::new()).unwrap();
    let has_lock = matches!(path, Key | Work | Both);
    let mint = matches!(path, Mint | Both);
    let has_type = mint || matches!(path, Transfer | Burn);
    let mut deps = vec![];
    // Public fixture seed only. Node experiments generate fresh signing keys.
    let key = SecretKey::from_byte_array(&[0x49; 32]).unwrap();
    let mut la = vec![0; 21];
    if path == Work {
        la[0] = 3;
    }
    if path != Work || matches!(c, NonemptyKey | WrongNonceAndKey) {
        la[1..].copy_from_slice(&blake(&events::public(&key))[..20]);
    }
    if c == KeyHash {
        la[1] ^= 1;
    }
    if c == Short {
        la.pop();
    }
    let lock = if has_lock {
        Program::load("lock").deploy(&mut ctx, lock_native, c != MissingVerifier, la, &mut deps)
    } else {
        ordinary.clone()
    };
    let count = if matches!(c, DuplicateIn | Second | StaleSecond) { 2 } else { 1 };
    let cells: Vec<_> = (0..count)
        .map(|i| {
            packed::CellInput::new_builder()
                .previous_output(packed::OutPoint::new([0x48; 32].pack(), i))
                .since(HEIGHT)
                .build()
        })
        .collect();
    let offset = u64::from(c == Offset);
    let mut origin = blake(&[cells[0].as_slice(), &offset.to_le_bytes()].concat());
    let mut signed_event = events::binding(&key, if c == BadTag { &[0; 32] } else { &origin });
    if c == BadMintSignature {
        signed_event["sig"] = events::binding(&key, &[9; 32])["sig"].clone();
    } else if c == InvalidMintFormat {
        signed_event["sig"] = json!("00".repeat(64));
    }
    if matches!(c, WrongOrigin | OriginBeforeTable) {
        origin[31] ^= 1;
    }
    let mut args = hex::decode(signed_event["id"].as_str().unwrap()).unwrap();
    if c == WrongId {
        args[0] ^= 1;
    }
    args.extend(origin);
    if c == ShortBinding {
        args.pop();
    }
    let ty = has_type
        .then(|| Program::load("binding").deploy(&mut ctx, type_native, mint && c != MissingVerifier, args, &mut deps));
    let mut b = TransactionBuilder::default().cell_deps(deps);
    for input in &cells {
        let t = if mint { Option::None } else { ty.clone() };
        ctx.create_cell_with_out_point(input.previous_output(), cell(&lock, t, 1000), Bytes::new());
        b = b.input(input.clone());
    }
    if offset > 0 {
        b = b.output(cell(&ordinary, Option::None, 200)).output_data(Bytes::new().pack());
    }
    let token = if path == Burn { Option::None } else { ty.clone() };
    let copies = if c == DuplicateOut { 2 } else { 1 };
    let amount = (u64::from(count) * 1000 - 200 * offset - 2) / copies;
    for _ in 0..copies {
        b = b.output(cell(&ordinary, token.clone(), amount)).output_data(Bytes::from_static(b"record").pack());
    }
    let raw = ctx.complete_tx(b.build());
    let mut witnesses = vec![vec![]; cells.len().max(offset as usize + 1)];
    let binding = (mint && c != MissingMint).then(|| serde_json::to_vec(&signed_event).unwrap());
    if mint {
        witnesses[offset as usize] = witness(Option::None, binding.clone());
    }
    if has_lock {
        let length = serde_json::to_vec(&event(&key, &[0; 32], path == Work, c)).unwrap().len();
        witnesses[0] = witness(Some(vec![0; length]), binding.clone());
        if cells.len() > 1 {
            witnesses[1] = vec![0x45, 0, 2];
        }
        if matches!(c, Extra | StaleExtra) {
            witnesses.push(vec![0x99; 4097]);
        }
        let digest = blake(&events::preimage(raw.hash().as_slice(), &witnesses));
        let value = event(&key, &digest, path == Work, c);
        let signed = serde_json::to_vec(&value).unwrap();
        assert_eq!(signed.len(), length);
        witnesses[0] = witness((c != MissingSeal).then_some(signed), binding.clone());
        if c == CorruptSibling {
            let sibling =
                witness(Some(serde_json::to_vec(&value).unwrap()), Some([binding.clone().unwrap(), vec![32]].concat()));
            witnesses[0] = sibling;
        }
        if matches!(c, StaleExtra | StaleSecond) {
            witnesses[1][0] ^= 1;
        }
    }
    match c {
        NoSlot => witnesses.clear(),
        BadTable | OriginBeforeTable => witnesses[0][4] = 15,
        BadSibling => witnesses[0] = witness(Option::None, Some(vec![0; 1])),
        EmptyEvent => witnesses[0] = witness(Some(vec![]), Option::None),
        EmptyMint => witnesses[0] = witness(Option::None, Some(vec![])),
        _ => (),
    }
    if c == BadSibling {
        // Invalid output_type length takes precedence over the absent seal.
        witnesses[0][16] = 2;
    }
    let tx = raw.as_advanced_builder().set_witnesses(witnesses.into_iter().map(|w| Bytes::from(w).pack()).collect()).build();
    let result = ctx.verify_tx(&tx, LIMIT);
    assert_eq!(result.is_ok(), accept, "{path:?}/{c:?} {lock_native}/{type_native} {result:?}");
    let mut row = json!({"tx_sha256":sha(tx.data().as_slice()),"tx_bytes":tx.data().as_slice().len(),"cycles":result.ok(),
        "witness_sha256":sha(tx.data().witnesses().as_slice()),
        "witness_vector_bytes":tx.data().witnesses().as_slice().len(),
        "witness_payload_bytes":tx.data().witnesses().into_iter().map(|w| w.raw_data().len()).sum::<usize>(),"accepted":accept});
    if has_lock {
        row["lock"] = group(&ctx, &tx, &lock, ScriptGroupType::Lock);
    }
    if let Some(ty) = ty {
        row["binding"] = group(&ctx, &tx, &ty, ScriptGroupType::Type);
    }
    for (name, native, used) in [("lock", lock_native, has_lock), ("binding", type_native, has_type)] {
        if !used {
            continue;
        }
        let program = Program::load(name);
        let generations = row[name]["generations"].as_array().unwrap();
        let delegated = native
            && c != MissingVerifier
            && if name == "lock" {
                !matches!(c, Short | NoSlot | BadTable | BadSibling | MissingSeal)
            } else {
                mint && !matches!(
                    c,
                    ShortBinding | DuplicateOut | WrongOrigin | MissingMint | NoSlot | BadTable | OriginBeforeTable
                )
            };
        assert_eq!(generations.len(), 1 + usize::from(delegated));
        for (i, vm) in generations.iter().enumerate() {
            assert_eq!(vm["generation"], i);
            assert_eq!(vm["sha256"], sha(if i == 0 && native { &program.native } else { &program.legacy }));
        }
    }
    assert_eq!(accept, (!has_lock || row["lock"]["exit"] == 0) && (!has_type || row["binding"]["exit"] == 0));
    row
}

#[test]
fn pairs() {
    let mut rows = vec![];
    for (path, c, accept) in [
        (Key, None, true),
        (Key, BadSignature, false),
        (Key, InvalidFormat, false),
        (Key, Short, false),
        (Key, KeyHash, false),
        (Key, Kind, false),
        (Key, Content, false),
        (Key, MissingSeal, false),
        (Key, Extra, true),
        (Key, StaleExtra, false),
        (Key, Second, true),
        (Key, StaleSecond, false),
        (Work, None, true),
        (Work, WrongNonce, false),
        (Work, NonemptyKey, false),
        (Mint, None, true),
        (Mint, BadMintSignature, false),
        (Mint, InvalidMintFormat, false),
        (Mint, WrongId, false),
        (Mint, WrongOrigin, false),
        (Mint, BadTag, false),
        (Mint, DuplicateOut, false),
        (Mint, ShortBinding, false),
        (Mint, MissingMint, false),
        (Mint, Offset, true),
        (Transfer, None, true),
        (Transfer, DuplicateIn, false),
        (Transfer, DuplicateOut, false),
        (Transfer, ShortBinding, false),
        (Burn, None, true),
        (Burn, ShortBinding, false),
        (Both, None, true),
        (Both, BadSignature, false),
        (Both, BadMintSignature, false),
        (Both, CorruptSibling, false),
        (Key, NoSlot, false),
        (Key, BadTable, false),
        (Key, BadSibling, false),
        (Key, EmptyEvent, false),
        (Work, WrongNonceAndKey, false),
        (Mint, NoSlot, false),
        (Mint, BadTable, false),
        (Mint, EmptyMint, false),
        (Mint, OriginBeforeTable, false),
    ] {
        eprintln!("{path:?} {c:?}");
        let rust = run(path, c, false, false, accept);
        let native = run(path, c, true, true, accept);
        let mut row = json!({"case":format!("{path:?}/{c:?}"),"rust":rust,"cellscript":native});
        if path == Both {
            row["native_lock"] = run(path, c, true, false, accept);
            row["native_type"] = run(path, c, false, true, accept);
        }
        for role in ["lock", "binding"] {
            for arm in ["cellscript", "native_type", "native_lock"] {
                if row.get(arm).is_some() {
                    assert_eq!(row["rust"][role]["exit"], row[arm][role]["exit"], "{path:?}/{c:?} {role} {arm}");
                }
            }
        }
        if c == WrongNonceAndKey {
            assert_eq!(row["rust"]["lock"]["exit"], 23);
        }
        if c == OriginBeforeTable {
            assert_eq!(row["rust"]["binding"]["exit"], 60);
        }
        rows.push(row);
    }
    let controls = json!({"missing_lock":run(Key,MissingVerifier,true,false,false),
        "missing_mint":run(Mint,MissingVerifier,false,true,false)});
    let text = serde_json::to_string_pretty(&json!({"pairs":rows,"controls":controls})).unwrap() + "\n";
    let (out, snapshot) = ("target/results.json", "docs/results.json");
    fs::write(out, &text).unwrap();
    assert_eq!(sha(text.as_bytes()), sha(&fs::read(snapshot).unwrap()));
}

#[test]
fn deployed_code_identity() {
    for (folder, name) in [("nostr-lock-script", "lock"), ("nostr-binding-type-script", "binding")] {
        let path = format!(".deps/upstream/deployment/mainnet/{folder}/info.json");
        let archived: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let tx: packed::Transaction =
            serde_json::from_value::<ckb_testtool::ckb_jsonrpc_types::Transaction>(archived["cell_tx"].clone())
                .unwrap()
                .into();
        let recipe = &archived["new_recipe"]["cell_recipes"][0];
        assert_eq!(recipe["tx_hash"], format!("0x{}", hex::encode(tx.calc_tx_hash().as_slice())));
        let output = tx.raw().outputs().get(0).unwrap();
        let script = output.type_().to_opt().unwrap();
        assert_eq!(recipe["type_id"], format!("0x{}", hex::encode(script.calc_script_hash().as_slice())));
        assert_eq!(recipe["occupied_capacity"], u64::from(output.capacity()));
        let bytes = tx.raw().outputs_data().get(0).unwrap().raw_data();
        assert_eq!(bytes, Program::load(name).legacy);
        let previous = &archived["last_recipe"]["cell_recipes"][0];
        assert_eq!(previous["data_hash"], recipe["data_hash"]);
        assert_eq!(previous["type_id"], recipe["type_id"]);
        assert_ne!(previous["tx_hash"], recipe["tx_hash"]);
    }
}

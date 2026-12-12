// SPDX-License-Identifier: MIT
//! Verify signed Nostr events, rebuild commitments and replay every signed path.
//! Adapted from the MIT iCKB local replay utilities, see NOTICE.md.
use super::*;
use cost_measurement::{CycleObservation, measure_group};
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
pub(super) fn unpack(raw: &Value) -> Result<packed::Transaction> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Transaction>(raw.clone())?.into())
}

pub(super) fn insert(vm: &mut Vm, raw: &Value, receipt: &Value) -> Result<packed::Transaction> {
    let tx = unpack(raw)?;
    let hash = tx.calc_tx_hash();
    ensure!(receipt["tx_hash"] == hex0x(hash.as_slice()));
    for (i, cell) in tx.raw().outputs().into_iter().enumerate() {
        let out = packed::OutPoint::new(hash.clone(), u32::try_from(i)?);
        ensure!(vm.get_cell(&out).is_none());
        let data = tx.raw().outputs_data().get(i).context("output data")?.raw_data();
        vm.create_cell_with_out_point(out, cell, data);
    }
    Ok(tx)
}

use ckb_testtool::{ckb_chain_spec::ChainSpec, ckb_script::ScriptGroupType, context::Context as Vm};
use ckb_types::core::{BlockBuilder, HeaderView, TransactionView};

const LIMIT: u64 = 100_000_000;

fn genesis(root: &Path, network: &Value, run: &Value) -> Result<Vm> {
    let path = root.join(".deps/ckb/test/template/specs/integration.toml");
    let resource = serde_json::from_value(json!({"file":path}))?;
    let genesis =
        ChainSpec::load_from(&resource).and_then(|spec| spec.build_genesis()).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    ensure!(network == &json!({"chain_id":"ckb_integration_test","genesis_hash":hex0x(genesis.hash().as_slice())}));
    let mut vm = Vm::new_with_deterministic_rng();
    let transactions = genesis.transactions();
    ensure!(transactions.len() == 2);
    for (i, tx) in transactions.iter().enumerate() {
        let hash = hex0x(tx.hash().as_slice());
        ensure!(run[["genesis_cellbase", "genesis_dep_groups"][i]] == hash);
        for (index, (cell, bytes)) in tx.outputs_with_data_iter().enumerate() {
            vm.create_cell_with_out_point(packed::OutPoint::new(tx.hash(), index as u32), cell, bytes);
        }
    }
    Ok(vm)
}

fn block(receipt: &Value, tx: &TransactionView) -> Result<HeaderView> {
    let status = &receipt["status"];
    let raw = &receipt["header"];
    let header: HeaderView = serde_json::from_value::<ckb_jsonrpc_types::HeaderView>(raw.clone())?.into();
    ensure!(raw["hash"] == hex0x(header.hash().as_slice()));
    ensure!(status["block_hash"] == raw["hash"] && status["block_number"] == raw["number"]);
    ensure!(status["status"] == "committed" && status["tx_index"] == "0x1");
    let rpc: ckb_jsonrpc_types::TransactionView = serde_json::from_value(receipt["cellbase"].clone())?;
    let cellbase: packed::Transaction = rpc.inner.into();
    ensure!(receipt["cellbase"]["hash"] == hex0x(cellbase.calc_tx_hash().as_slice()));
    let cellbase = cellbase.into_view();
    ensure!(cellbase.is_cellbase() && receipt["cellbase"]["inputs"][0]["since"] == raw["number"]);
    let block = BlockBuilder::default().transaction(cellbase).transaction(tx.clone()).build();
    ensure!(block.transactions_root() == header.transactions_root());
    Ok(header)
}

fn replay_groups(vm: &Vm, name: &str, receipt: &Value, tx: &TransactionView) -> Result<()> {
    let total = vm.verify_tx(tx, LIMIT)?;
    ensure!(receipt["cycles"] == format!("0x{total:x}"));
    let mut costs = Vec::new();
    let mut inputs = Vec::new();
    let mut locks = Vec::new();
    for input in tx.inputs() {
        let cell = vm.get_cell(&input.previous_output()).context("parent cell")?.0;
        if !locks.contains(&cell.lock()) {
            locks.push(cell.lock());
        }
        inputs.push(cell);
    }
    let mut types = Vec::new();
    for cell in inputs.into_iter().chain(tx.outputs()) {
        if let Some(script) = cell.type_().to_opt()
            && !types.contains(&script)
        {
            types.push(script);
        }
    }
    let groups = locks.iter().map(|s| (s, ScriptGroupType::Lock)).chain(types.iter().map(|s| (s, ScriptGroupType::Type)));
    for (script, role) in groups {
        let measured = measure_group(vm, tx, script, role, LIMIT);
        let CycleObservation::Measured { cycles, exit_code: 0 } = measured.observation else {
            bail!("unexpected {name} group result {measured:?}");
        };
        costs.push(cycles);
    }
    ensure!(costs.iter().sum::<u64>() == total);
    eprintln!("{name} {} {costs:?} = {total}", receipt["tx_hash"]);
    Ok(())
}

fn matches_body(tx: &Value, mut expected: Value) -> Result<()> {
    expected["witnesses"] = tx["witnesses"].clone();
    ensure!(*tx == expected, "unexpected transaction body");
    Ok(())
}

use secp256k1::{Secp256k1, XOnlyPublicKey, schnorr::Signature};
use sha2::{Digest, Sha256};

fn event(encoded: &[u8], public: &[u8; 32], kind: u16, value: &[u8], bad_signature: bool, stale: bool) -> Result<Value> {
    let parsed: Value = serde_json::from_slice(encoded)?;
    let label = if kind == 0 { "ckb_global_unique_id" } else { "ckb_sighash_all" };
    ensure!(parsed["pubkey"] == hex::encode(public) && parsed["kind"] == kind);
    ensure!(parsed["content"] == if kind == 0 { "Bound record" } else { events::CONTENT });
    ensure!(parsed["tags"][0][0] == label);
    ensure!((parsed["tags"] == json!([[label, hex::encode(value)]])) != stale);
    let payload = json!([0, parsed["pubkey"], parsed["created_at"], parsed["kind"], parsed["tags"], parsed["content"]]);
    let id = Sha256::digest(serde_json::to_vec(&payload)?);
    ensure!(parsed["id"] == hex::encode(id));
    let signature = hex::decode(parsed["sig"].as_str().context("signature")?)?;
    let sig = Signature::from_byte_array(signature.try_into().map_err(|_| anyhow::anyhow!("signature length"))?);
    let pk = XOnlyPublicKey::from_byte_array(public)?;
    ensure!(Secp256k1::new().verify_schnorr(&sig, &id, &pk).is_err() == bad_signature);
    Ok(parsed)
}

fn verify_witness(tx: &Value, public: &[u8; 32], t: &Trial, mint: bool, exit: i8) -> Result<()> {
    let raw = unpack(tx)?;
    ensure!(raw.raw().inputs().len() == 1 && raw.witnesses().len() == 1);
    let bytes = raw.witnesses().get(0).context("witness")?.raw_data();
    let args = packed::WitnessArgs::from_slice(&bytes)?;
    let lock = args.lock().to_opt().context("lock")?.raw_data();
    let sibling = args.output_type().to_opt().map(|b| b.raw_data());
    ensure!(args.input_type().is_none() && sibling.is_some() == mint);
    ensure!(bytes.as_ref() == witness(&lock, sibling.as_deref()));
    event(&lock, public, events::KIND, &digest(tx, lock.len(), sibling.as_deref())?, exit == 18, exit == 11)?;
    if let Some(binding) = sibling {
        let typed = event(&binding, public, 0, &t.origin()?, exit == 50, false)?;
        ensure!(tx["outputs"][0]["type"] == t.binding(typed["id"].as_str().context("binding id")?)?);
    }
    Ok(())
}

fn replay(report: &Value) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let run = &report["run"];
    let rev = include_str!("../ckb.rev").trim();
    ensure!(
        report["revision"] == rev
            && report["ckb"].as_str().context("version")?.starts_with(&format!("ckb 0.207.0 ({} ", &rev[..7]))
    );
    let mut vm = genesis(root, &report["network"], run)?;
    vm.set_capture_debug(true);
    let code = binaries(root)?;
    let hashes: Vec<_> = code.iter().map(|v| ckb_hash_hex(v)).collect();
    let deployment = &run["deployment"];
    let mut restored = deployment["tx"].clone();
    for (i, elf) in code.iter().enumerate() {
        ensure!(restored["outputs_data"][i] == json!({"sha256":sha256_hex(elf)}));
        restored["outputs_data"][i] = json!(hex0x(elf));
        ensure!(restored["outputs"][i] == output((elf.len() as u64 + 100) * SHANNONS, &always_success_lock("0x")));
    }
    let public: [u8; 32] =
        decode_hex(run["public_key"].as_str().context("public")?)?.try_into().map_err(|_| anyhow::anyhow!("key length"))?;
    let recipient: [u8; 32] = decode_hex(run["recipient_key"].as_str().context("recipient")?)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("recipient key length"))?;
    ensure!(recipient != public);
    let mut height = block(deployment, &insert(&mut vm, &restored, deployment)?.into_view())?.number();
    ensure!(run["trials"].as_object().context("trials")?.len() == 4);
    for (i, (mode, programs)) in MODES.into_iter().enumerate() {
        let t = Trial { recipient: &recipient, deployment, programs, hashes: &hashes, slot: 4 + i };
        ensure!(restored["outputs"][t.slot] == output(FUND, &wallet(&hashes[programs[0]], &public)));
        let trial = &run["trials"][mode];
        let ty = &trial["stages"][0]["tx"]["outputs"][0]["type"];
        let controls = t.controls();
        let failures = trial["rejections"].as_array().context("rejections")?;
        ensure!(failures.len() == controls.len() + 1);
        for ((label, role, exit), item) in controls.into_iter().zip(failures) {
            let raw = &item["tx"];
            let omit = label.starts_with("missing").then_some(role);
            matches_body(raw, t.tx(0, deployment, ty, omit)?)?;
            verify_witness(raw, &public, &t, true, exit)?;
            let source = if role == 0 { "Inputs[0].Lock" } else { "Outputs[0].Type" };
            let hash = &hashes[programs[role]];
            ensure!(item["label"] == label && item["status"] == "rejected" && item["matched_expected"] == true);
            ensure!(item["expected"] == json!({"source":source,"data_hash":hash,"error_code":exit}));
            let reason = item["reason"].as_str().context("reject reason")?;
            ensure!(
                reason.contains(source) && reason.contains(&hash[2..]) && reason.contains(&format!("error code {exit} "))
            );
            let tx = unpack(raw)?.into_view();
            let (script, group) = if role == 0 {
                (
                    vm.get_cell(&tx.inputs().get(0).unwrap().previous_output()).context("input")?.0.lock(),
                    ScriptGroupType::Lock,
                )
            } else {
                (tx.outputs().get(0).unwrap().type_().to_opt().context("type")?, ScriptGroupType::Type)
            };
            let result = measure_group(&vm, &tx, &script, group, LIMIT);
            ensure!(matches!(result.observation,CycleObservation::Measured{exit_code,..} if exit_code==exit));
            ensure!(vm.verify_tx(&tx, LIMIT).is_err());
        }
        let mut prev = deployment;
        let stages = trial["stages"].as_array().context("stages")?;
        ensure!(stages.len() == 3);
        for (phase, receipt) in stages.iter().enumerate() {
            let raw = &receipt["tx"];
            matches_body(raw, t.tx(phase, prev, ty, None)?)?;
            if phase == 2 {
                let rejected = failures.last().context("former owner")?;
                let prior = &rejected["tx"];
                let hash = &hashes[programs[0]];
                ensure!(
                    rejected["label"] == "former owner after transfer"
                        && rejected["status"] == "rejected"
                        && rejected["matched_expected"] == true
                );
                ensure!(rejected["expected"] == json!({"source":"Inputs[0].Lock","data_hash":hash,"error_code":26}));
                let reason = rejected["reason"].as_str().context("reason")?;
                ensure!(
                    reason.contains("Inputs[0].Lock") && reason.contains(&hash[2..]) && reason.contains("error code 26 ")
                );
                matches_body(prior, raw.clone())?;
                verify_witness(prior, &public, &t, false, 0)?;
                let tx = unpack(prior)?.into_view();
                let owner = vm.get_cell(&tx.inputs().get(0).unwrap().previous_output()).context("recipient")?.0.lock();
                let rejected = measure_group(&vm, &tx, &owner, ScriptGroupType::Lock, LIMIT);
                ensure!(matches!(rejected.observation, CycleObservation::Measured { exit_code: 26, .. }));
                ensure!(vm.verify_tx(&tx, LIMIT).is_err());
            }
            verify_witness(raw, if phase == 2 { &recipient } else { &public }, &t, phase == 0, 0)?;
            let tx = insert(&mut vm, raw, receipt)?.into_view();
            let header = block(receipt, &tx)?;
            ensure!(header.number() > height);
            height = header.number();
            replay_groups(&vm, &format!("{mode}/{phase}"), receipt, &tx)?;
            prev = receipt;
        }
    }
    Ok(())
}

#[test]
fn replay_signed() -> Result<()> {
    let root = std::env::var("RUN_DIR").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../docs").to_owned());
    let report: Value = serde_json::from_slice(&fs::read(Path::new(&root).join("signed.json"))?)?;
    replay(&report)?;
    for path in [
        "/run/public_key",
        "/run/recipient_key",
        "/run/trials/native-type/rejections/4/tx/witnesses/0",
        "/run/deployment/tx/outputs_data/2/sha256",
        "/run/trials/original/rejections/1/tx/witnesses/0",
        "/run/trials/cellscript/stages/1/tx/cell_deps",
        "/run/trials/native-lock/stages/0/header/transactions_root",
    ] {
        let mut changed = report.clone();
        *changed.pointer_mut(path).context("mutated receipt")? = Value::Null;
        ensure!(replay(&changed).is_err(), "accepted mutation of {path}");
    }
    Ok(())
}

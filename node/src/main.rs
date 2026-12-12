// SPDX-License-Identifier: MIT
//! Isolated local CKB transactions. Shared signing and node helpers adapted
//! from the MIT CellScript Proxy Locks research harness, see NOTICE.md.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::SecretKey;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};
fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn build(inputs: &[Value], outputs: Vec<Value>, deps: Vec<Value>) -> Result<Value> {
    let data = vec!["0x".into(); outputs.len()];
    transaction(inputs, outputs, data, deps, vec!["0x".into(); inputs.len()], vec![])
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            let block = net.get_block(state["block_hash"].as_str().context("block hash")?)?;
            let txs = block["transactions"].as_array().context("transactions")?;
            ensure!(txs.len() == 2 && txs[1]["hash"] == hash);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx,
                "header":block["header"],"cellbase":txs[0]}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

#[path = "../../shared/events.rs"]
mod events;
#[path = "../../research/admission/programs.rs"]
mod programs;
use programs::{MODES, PROGRAMS};

const FUND: u64 = 600 * SHANNONS;

fn binaries(root: &Path) -> Result<Vec<Vec<u8>>> {
    let frozen: Value = serde_json::from_slice(&fs::read(root.join("docs/compiler.json"))?)?;
    let mut code = vec![];
    for old in [true, false] {
        for (name, _) in PROGRAMS {
            let path = if old { format!("target/reference/nostr-{name}") } else { format!("target/artifacts/{name}.elf") };
            let bytes = fs::read(root.join(path))?;
            let expected = &frozen[name][if old { "original" } else { "program" }];
            ensure!(expected["elf_sha256"] == sha256_hex(&bytes)[2..]);
            code.push(bytes);
        }
    }
    Ok(code)
}

fn wallet(hash: &str, public: &[u8]) -> Value {
    let mut args = vec![0];
    args.extend(&ckb_hash(public)[..20]);
    json!({"code_hash":hash,"hash_type":"data2","args":hex0x(&args)})
}

fn deploy(net: &mut CkbDevnet, base: &str, code: &[Vec<u8>], public: &[u8]) -> Result<Value> {
    let always = always_success_lock("0x");
    let caps: Vec<_> = code.iter().map(|v| (v.len() as u64 + 100) * SHANNONS).collect();
    let need = caps.iter().sum::<u64>() + 4 * FUND;
    let funding = net.collect_spendable(need + 1000 * SHANNONS)?;
    let mut outputs: Vec<_> = caps.iter().map(|cap| output(*cap, &always)).collect();
    for (_, [lock, _]) in MODES {
        outputs.push(output(FUND, &wallet(&ckb_hash_hex(&code[lock]), public)));
    }
    outputs.push(output(funding["total_capacity"].as_u64().context("funding")? - need - SHANNONS, &always));
    let mut tx = build(funding_cells(&funding), outputs, vec![always_success_dep(base)])?;
    for (i, bytes) in code.iter().enumerate() {
        tx["outputs_data"][i] = json!(hex0x(bytes));
    }
    commit(net, &tx, "deploy and fund four combinations")
}

fn raw(tx: &Value) -> Result<packed::Transaction> {
    Ok(serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone())?.into())
}
fn witness(event: &[u8], output: Option<&[u8]>) -> Vec<u8> {
    packed::WitnessArgs::new_builder()
        .lock(Some(Bytes::copy_from_slice(event)).pack())
        .output_type(output.map(Bytes::copy_from_slice).pack())
        .build()
        .as_slice()
        .to_vec()
}
fn digest(tx: &Value, length: usize, typed: Option<&[u8]>) -> Result<[u8; 32]> {
    Ok(ckb_hash(&events::preimage(raw(tx)?.calc_tx_hash().as_slice(), &[witness(&vec![0; length], typed)])))
}
fn sign(tx: &mut Value, key: &SecretKey, binding: Option<&[u8]>, bad: bool) -> Result<()> {
    let len = serde_json::to_vec(&events::authorization(key, &[0; 32]))?.len();
    let mut event = events::authorization(key, &digest(tx, len, binding)?);
    if bad {
        event["sig"] = events::authorization(key, &[7; 32])["sig"].clone();
    }
    let bytes = serde_json::to_vec(&event)?;
    ensure!(bytes.len() == len);
    tx["witnesses"][0] = json!(hex0x(&witness(&bytes, binding)));
    Ok(())
}

struct Trial<'a> {
    recipient: &'a [u8; 32],
    deployment: &'a Value,
    programs: [usize; 2],
    hashes: &'a [String],
    slot: usize,
}

impl Trial<'_> {
    fn origin(&self) -> Result<[u8; 32]> {
        let point: packed::OutPoint = serde_json::from_value::<ckb_jsonrpc_types::OutPoint>(out_point(
            committed_transaction_hash(self.deployment)?,
            self.slot as u64,
        ))?
        .into();
        let first = packed::CellInput::new_builder().previous_output(point).build();
        Ok(ckb_hash(&[first.as_slice(), &0_u64.to_le_bytes()].concat()))
    }
    fn tx(&self, phase: usize, parent: &Value, ty: &Value, omit: Option<usize>) -> Result<Value> {
        let mut indexes = self.programs.to_vec();
        if self.programs[0] == 2 {
            indexes.push(0);
        }
        if self.programs[1] == 3 && phase == 0 {
            indexes.push(1);
        }
        let hash = committed_transaction_hash(self.deployment)?;
        let deps = indexes
            .into_iter()
            .filter(|i| Some(*i) != omit)
            .map(|i| json!({"dep_type":"code","out_point":out_point(hash,i as u64)}))
            .collect();
        let recipient = wallet(&self.hashes[self.programs[0]], self.recipient);
        let wallet = if phase == 0 { &self.deployment["tx"]["outputs"][self.slot]["lock"] } else { &recipient };
        let mut out = output(FUND - (phase + 1) as u64 * SHANNONS, wallet);
        if phase != 2 {
            out["type"] = ty.clone();
        }
        let mut tx = build(&[input(parent, if phase == 0 { self.slot as u64 } else { 0 })], vec![out], deps)?;
        tx["outputs_data"][0] = json!(hex0x([b"mint".as_slice(), b"transfer", b"retired"][phase]));
        Ok(tx)
    }
    fn binding(&self, id: &str) -> Result<Value> {
        let args = [decode_hex(&format!("0x{id}"))?, self.origin()?.to_vec()].concat();
        Ok(json!({"code_hash":self.hashes[self.programs[1]],"hash_type":"data2","args":hex0x(&args)}))
    }
    fn controls(&self) -> Vec<(&'static str, usize, i8)> {
        let mut tests =
            vec![("wrong lock signature", 0, 18), ("wrong event signature", 1, 50), ("stale shared witness", 0, 11)];
        if self.programs[0] == 2 {
            tests.push(("missing lock verifier", 0, 5));
        }
        if self.programs[1] == 3 {
            tests.push(("missing mint verifier", 1, 5));
        }
        tests
    }
}

fn run(net: &mut CkbDevnet, genesis: &Value, code: &[Vec<u8>]) -> Result<Value> {
    let cellbase = genesis["transactions"][0]["hash"].as_str().context("cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("groups")?;
    let mut seed = [0; 32];
    getrandom::fill(&mut seed)?;
    let key = SecretKey::from_byte_array(&seed)?;
    let public = events::public(&key);
    getrandom::fill(&mut seed)?;
    let next = SecretKey::from_byte_array(&seed)?;
    let recipient = events::public(&next);
    ensure!(recipient != public);
    let mut deployment = deploy(net, cellbase, code, &public)?;
    let hashes: Vec<_> = code.iter().map(|v| ckb_hash_hex(v)).collect();
    let mut rows = json!({});
    for (offset, (name, programs)) in MODES.into_iter().enumerate() {
        let trial = Trial { recipient: &recipient, deployment: &deployment, programs, slot: 4 + offset, hashes: &hashes };
        let event = events::binding(&key, &trial.origin()?);
        let ty = trial.binding(event["id"].as_str().context("event")?)?;
        let typed = serde_json::to_vec(&event)?;
        let mut denied = vec![];
        for (label, role, exit) in trial.controls() {
            let omit = label.starts_with("missing").then_some(role);
            let mut tx = trial.tx(0, &deployment, &ty, omit)?;
            let mut other = event.clone();
            if role == 1 && exit == 50 {
                other["sig"] = events::binding(&key, &[0; 32])["sig"].clone();
            }
            let bytes = serde_json::to_vec(&other)?;
            sign(&mut tx, &key, Some(&bytes), exit == 18)?;
            if exit == 11 {
                let w = packed::WitnessArgs::from_slice(&raw(&tx)?.witnesses().get(0).unwrap().raw_data())?;
                let stale = [bytes, vec![32]].concat();
                tx["witnesses"][0] = json!(hex0x(&witness(&w.lock().to_opt().unwrap().raw_data(), Some(&stale))));
            }
            let source = if role == 0 { "Inputs[0].Lock" } else { "Outputs[0].Type" };
            let mut failure =
                net.dry_run_rejects(&tx, label, Some(source), Some(&hashes[programs[role]]), Some(exit.into()))?;
            failure["tx"] = tx;
            denied.push(failure);
        }
        let mut stages = vec![];
        for phase in 0..3 {
            let parent = stages.last().unwrap_or(&deployment);
            let mut tx = trial.tx(phase, parent, &ty, None)?;
            if phase == 2 {
                let mut prior = tx.clone();
                sign(&mut prior, &key, None, false)?;
                let mut rejected = net.dry_run_rejects(
                    &prior,
                    "former owner after transfer",
                    Some("Inputs[0].Lock"),
                    Some(&hashes[programs[0]]),
                    Some(26),
                )?;
                rejected["tx"] = prior;
                denied.push(rejected);
            }
            sign(&mut tx, if phase == 2 { &next } else { &key }, (phase == 0).then_some(typed.as_slice()), false)?;
            stages.push(commit(net, &tx, &format!("{name} step {phase}"))?);
        }
        rows[name] = json!({"stages":stages,"rejections":denied});
    }
    for (i, elf) in code.iter().enumerate() {
        deployment["tx"]["outputs_data"][i] = json!({"sha256":sha256_hex(elf)});
    }
    Ok(
        json!({"deployment":deployment,"genesis_cellbase":cellbase,"genesis_dep_groups":groups,"trials":rows,"recipient_key":hex0x(&recipient),"public_key":hex0x(&public)}),
    )
}
fn main() -> Result<()> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "wrong version");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let code = binaries(Path::new("."))?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let run = run(&mut net, &genesis, &code)?;
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),"network":network,"run":run});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;

// SPDX-License-Identifier: MIT
use cellscript_nostr_binding::{compile, sha};
use serde_json::{Value, json};
use std::fs;

fn load(file: &str) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

fn archival(name: &str, folder: &str, migration: &str) -> Value {
    let root = format!(".deps/upstream/deployment/mainnet/{folder}");
    let info = load(&format!("{root}/info.json"));
    let latest = load(&format!("{root}/migrations/{migration}.json"));
    assert_eq!(info["new_recipe"]["cell_recipes"], latest["cell_recipes"]);
    let recipe = &latest["cell_recipes"][0];
    assert_eq!(recipe["index"], 0);
    assert_eq!(recipe["name"], name);
    let code = hex::decode(info["cell_tx"]["outputs_data"][0].as_str().unwrap().strip_prefix("0x").unwrap()).unwrap();
    let expected = include_str!("../.deps/upstream/checksums.txt")
        .lines()
        .find(|s| s.ends_with(&format!("/{name}")))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    assert_eq!(sha(&code), expected);
    let data_hash = hex::encode(cellscript::ckb_blake2b256(&code));
    assert_eq!(recipe["data_hash"], format!("0x{data_hash}"));
    assert_eq!(recipe["occupied_capacity"], (code.len() as u64 + 126) * 100_000_000);
    let slot = if name == "nostr-lock" { "lock" } else { "binding" };
    fs::create_dir_all("target/reference").unwrap();
    fs::write(format!("target/reference/{name}"), &code).unwrap();
    let item = compile(slot);
    let trusted = &item["trusted"][0];
    assert_eq!(trusted["code_hash"], data_hash);
    assert_eq!(trusted["compiler_proves_internal_semantics"], false);
    json!({"original":{"elf_bytes":code.len(),"elf_sha256":sha(&code),"recipe":recipe},
        "program":item})
}
fn main() {
    let reports = json!({"lock":archival("nostr-lock","nostr-lock-script","2026-01-14-051715"),
       "binding":archival("nostr-binding","nostr-binding-type-script","2026-01-14-050950")});
    fs::write("target/compiler.json", serde_json::to_string_pretty(&reports).unwrap() + "\n").unwrap();
}

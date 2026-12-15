// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript::{CompileEntryScope, CompileOptions, ExecutableSurfacePolicy};
use cellscript_artifact_checker::{CheckerBudgets, check_bundle};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;

pub fn sha(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

pub fn compile(name: &str) -> Value {
    let dir = Utf8Path::new("target/artifacts");
    let entry = if name == "binding" { "verify" } else { "authorize" };
    let src = name;
    let diagnostics = cellscript::CompilerDiagnostics::default();
    let scope =
        if name == "binding" { CompileEntryScope::Action(entry.into()) } else { CompileEntryScope::Lock(entry.into()) };
    fs::create_dir_all(dir).unwrap();
    let elf = dir.join(format!("{name}.elf"));
    let program = cellscript::compile_path_with_executable_surface_policy(
        src,
        CompileOptions {
            diagnostics,
            target: Some("riscv64-elf".into()),
            target_profile: Some("ckb".into()),
            ..Default::default()
        },
        Some(scope),
        ExecutableSurfacePolicy::DenyFailClosed,
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    program.validate().unwrap();
    program.write_to_path(&elf).unwrap();
    let meta = program.default_metadata_path(&elf);
    program.write_metadata_to_path(&meta).unwrap();
    let (record, map) = program.write_verified_artifact_sidecars(&elf).unwrap().unwrap();
    let checked = check_bundle(
        &fs::read(&elf).unwrap(),
        &fs::read(&meta).unwrap(),
        &fs::read(record).unwrap(),
        &fs::read(map).unwrap(),
        &CheckerBudgets::default(),
    )
    .unwrap();
    assert!(!checked.semantic_equivalence_claimed);
    let strict = cellscript::proof_plan::soundness::check_metadata(&program.metadata, true);
    assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
    let plan = &program.metadata.runtime.proof_plan;
    assert!(!plan.is_empty());
    for item in plan {
        assert!(item.on_chain_checked);
        if item.category == "failure-abi" {
            let prefix = if name == "binding" {
                "nostr::binding::BindingError::"
            } else {
                "nostr::authorization::AuthorizationError::"
            };
            assert_eq!(item.status, "checked");
            assert!(item.feature.starts_with(prefix));
        } else {
            assert!(matches!(item.status.as_str(), "ckb-runtime" | "trusted-external"));
        }
        assert_eq!(item.codegen_coverage_status, "covered");
    }
    let external = plan.iter().filter(|p| p.status == "trusted-external").count();
    assert_eq!(external, 1);
    let effects = if entry == "verify" {
        &program.metadata.actions.iter().find(|a| a.name == entry).unwrap().effects
    } else {
        &program.metadata.locks.iter().find(|a| a.name == entry).unwrap().effects
    };
    json!({
        "compiler": include_str!("../compiler.rev").trim(),
        "upstream": include_str!("../upstream.rev").trim(),
        "source_sha256":sha(&fs::read(format!("{name}/src/main.cell")).unwrap()),
        "elf_sha256":sha(&program.artifact_bytes), "elf_bytes":program.artifact_bytes.len(),
        "strict_issues":strict.issue_count,
        "proof_records":plan.len(),"external_obligations":external,
        "covered_runtime_features": plan.iter().map(|p| &p.feature).collect::<Vec<_>>(),
        "checker": {
            "version":checked.checker_version,
            "binding":checked.binding_verification,
            "structural":checked.structural_verification,
            "lowering_record":checked.lowering_record_verification,
            "typed_semantics":checked.typed_semantics_verification,
            "ckb_vm_evidence":checked.ckb_vm_evidence,
            "chain_evidence":checked.chain_evidence,
        },
        "proof_plan_sha256":sha(&serde_json::to_vec(plan).unwrap()),
        "trusted": program.metadata.runtime.trusted_external_verifiers, "entry": entry, "effects":effects,
        "semantic_equivalence_claimed":checked.semantic_equivalence_claimed,
    })
}

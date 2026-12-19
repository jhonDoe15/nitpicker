//! Tests for the engine's Python module: strict parse policy, target versions, UTF-16 positions,
//! custom rules (`check-rules`, `test-rules`, `tree`, `python`), structure facts, import scan,
//! full facts and near-duplicate units.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn run_engine(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(args)
        .current_dir(ROOT)
        .output()
        .expect("engine runs")
}

fn engine_ok(args: &[&str]) -> String {
    let output = run_engine(args);
    assert!(
        output.status.success(),
        "{args:?} failed ({:?}):\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("utf-8")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nitpicker-python-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn custom_rules_check_test_tree_and_list_rules() {
    let rules = format!("{ROOT}/tests/fixtures/python/rules");
    let sample = format!("{ROOT}/tests/fixtures/python/rules/sample.py");

    engine_ok(&["check-rules", &rules]);
    engine_ok(&["test-rules", &rules]);

    let tree = engine_ok(&["tree", "--language", "python", &sample]);
    assert!(tree.contains("Module 1:1"), "{tree}");
    assert!(tree.contains("FunctionDef 1:1"), "{tree}");
    assert!(tree.contains("Call 2:12"), "{tree}");

    let listed: Value = serde_json::from_str(&engine_ok(&["list-rules", "--language", "python", "--json", "--custom-rules", &rules]))
        .expect("json");
    let items = listed.as_array().expect("array");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], "custom/no-eval");
    assert_eq!(items[0]["language"], "python");
}

#[test]
fn parse_policy_rejects_syntax_errors_nul_bytes_and_unsupported_syntax() {
    let dir = temp_dir("parse-policy");
    let valid = dir.join("ok.py");
    let broken = dir.join("broken.py");
    let nul = dir.join("nul.py");
    let match_file = dir.join("match_stmt.py");
    let type_alias = dir.join("type_alias.py");

    std::fs::write(&valid, "def ok():\n    return eval('1')\n").unwrap();
    std::fs::write(&broken, "def broken(:\n    return eval('1')\n").unwrap();
    std::fs::write(&nul, b"x = '\x00'\neval('1')\n").unwrap();
    std::fs::write(&match_file, "def f(x):\n    match x:\n        case 1:\n            return eval('1')\n").unwrap();
    std::fs::write(&type_alias, "type Pair[T] = tuple[T, T]\ndef g():\n    return eval('1')\n").unwrap();

    let rules = format!("{ROOT}/tests/fixtures/python/rules");

    let py39_report: Value = serde_json::from_str(&engine_ok(&[
        "python",
        valid.to_str().unwrap(),
        broken.to_str().unwrap(),
        nul.to_str().unwrap(),
        match_file.to_str().unwrap(),
        type_alias.to_str().unwrap(),
        "--target-version",
        "py39",
        "--custom-rules",
        &rules,
    ]))
    .expect("json");

    let findings = py39_report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "only valid file should be checked: {findings:?}");
    assert!(findings[0]["file"].as_str().unwrap().ends_with("ok.py"));

    let hand_backs = py39_report["handBacks"].as_array().unwrap();
    assert_eq!(hand_backs.len(), 4, "broken, nul, match, type_alias all unparsed under py39: {hand_backs:?}");
    for hb in hand_backs {
        assert_eq!(hb["reason"], "unparsed");
        assert_eq!(hb["rules"], serde_json::json!(["*"]));
    }

    let py312_report: Value = serde_json::from_str(&engine_ok(&[
        "python",
        match_file.to_str().unwrap(),
        type_alias.to_str().unwrap(),
        "--target-version",
        "py312",
        "--custom-rules",
        &rules,
    ]))
    .expect("json");
    assert_eq!(py312_report["handBacks"].as_array().unwrap().len(), 0);
    assert_eq!(py312_report["findings"].as_array().unwrap().len(), 2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stability_fixtures_non_ascii_utf16_tabs_crlf_latin1_and_modern_syntax() {
    let dir = temp_dir("stability");
    let utf16_file = dir.join("unicode_crlf.py");
    std::fs::write(
        &utf16_file,
        "def greet(name: str) -> str:\r\n\tmsg = \"😀\" + eval(name)\r\n\treturn f\"{msg}\"\r\n",
    )
    .unwrap();

    let latin1_file = dir.join("latin1.py");
    std::fs::write(&latin1_file, b"# -*- coding: latin-1 -*-\ndef caf\xe9(x):\n    return x\n").unwrap();

    let rules = format!("{ROOT}/tests/fixtures/python/rules");
    let report: Value = serde_json::from_str(&engine_ok(&[
        "python",
        utf16_file.to_str().unwrap(),
        latin1_file.to_str().unwrap(),
        "--custom-rules",
        &rules,
    ]))
    .expect("json");

    assert_eq!(report["handBacks"].as_array().unwrap().len(), 0);
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["line"], 2);
    // "\tmsg = \"😀\" + " = 1 + 7 + 2 (surrogate pair) + 4 = 14 UTF-16 units -> column 15
    assert_eq!(findings[0]["column"], 15);

    let sarif: Value = serde_json::from_str(&engine_ok(&[
        "python",
        utf16_file.to_str().unwrap(),
        "--custom-rules",
        &rules,
        "--format",
        "sarif",
    ]))
    .expect("sarif json");
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(sarif["runs"][0]["results"].as_array().unwrap().len(), 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn python_structure_import_scan_and_reuse_match_expected_shapes() {
    let dir = temp_dir("facts");
    let src = dir.join("pkg");
    std::fs::create_dir_all(&src).unwrap();
    let sample = src.join("service.py");
    std::fs::write(
        &sample,
        r#"from __future__ import annotations
from typing import TYPE_CHECKING
from dataclasses import dataclass

if TYPE_CHECKING:
    from .models import User

@dataclass
class Order:
    item: str
    qty: int

    def total(self, price: int) -> int:
        """Compute total price."""
        if self.qty > 0:
            return self.qty * price
        return 0


def helper(x: int) -> int:
    if x > 0:
        return x * 2
    return 0
"#,
    )
    .unwrap();

    let list = dir.join("files.txt");
    std::fs::write(&list, "pkg/service.py\n").unwrap();
    let structure_out = dir.join("structure.json");
    let classes_out = dir.join("classes.json");

    engine_ok(&[
        "python-structure",
        "--project",
        dir.to_str().unwrap(),
        "--files",
        list.to_str().unwrap(),
        "--structure",
        structure_out.to_str().unwrap(),
        "--classes",
        classes_out.to_str().unwrap(),
    ]);

    let structure: Value = serde_json::from_str(&std::fs::read_to_string(&structure_out).unwrap()).unwrap();
    let functions = structure.as_array().unwrap();
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[0]["name"], "Order.total");
    assert_eq!(functions[0]["parameters"], 1);
    assert_eq!(functions[0]["maxControlNesting"], 1);
    assert_eq!(functions[1]["name"], "helper");

    let classes: Value = serde_json::from_str(&std::fs::read_to_string(&classes_out).unwrap()).unwrap();
    assert_eq!(classes["pkg/service.py"]["classes"][0]["kind"], "record");
    assert_eq!(classes["pkg/service.py"]["classes"][0]["fields"], 2);
    assert_eq!(classes["pkg/service.py"]["classes"][0]["methods"], 1);

    let req = dir.join("req.json");
    std::fs::write(
        &req,
        serde_json::json!({ "root": dir.to_str().unwrap(), "files": ["pkg/service.py"], "facts": false }).to_string(),
    )
    .unwrap();
    let imports_out: Value = serde_json::from_str(&engine_ok(&[
        "python-import-scan",
        "--request",
        req.to_str().unwrap(),
    ]))
    .unwrap();
    let imps = imports_out["pkg/service.py"].as_array().unwrap();
    assert_eq!(imps.len(), 4);
    assert_eq!(imps[3]["typeOnly"], true);
    assert_eq!(imps[3]["module"], "models");

    let facts_req = dir.join("facts-req.json");
    std::fs::write(
        &facts_req,
        serde_json::json!({ "root": dir.to_str().unwrap(), "files": ["pkg/service.py"], "facts": true }).to_string(),
    )
    .unwrap();
    let facts_out: Value = serde_json::from_str(&engine_ok(&[
        "python-import-scan",
        "--request",
        facts_req.to_str().unwrap(),
    ]))
    .unwrap();
    let entry = &facts_out["pkg/service.py"];
    assert_eq!(entry["docComments"].as_array().unwrap().len(), 1);
    assert_eq!(entry["nearDuplicateUnits"].as_array().unwrap().len(), 2);
    assert_eq!(entry["definitions"].as_array().unwrap().len(), 2);

    let reuse = engine_ok(&["python-reuse", sample.to_str().unwrap()]);
    let mut reuse_lines = reuse.lines();
    let header: Value = serde_json::from_str(reuse_lines.next().unwrap()).unwrap();
    assert_eq!(header["command"], "python-reuse");
    assert_eq!(header["schemaVersion"], 1);
    let first_line: Value = serde_json::from_str(reuse_lines.next().unwrap()).unwrap();
    assert_eq!(first_line["nearDuplicateUnits"].as_array().unwrap().len(), 2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escapes_fixture_with_nul_byte_is_rejected_like_python_ast() {
    let escapes = Path::new(ROOT)
        .parent()
        .unwrap()
        .join("languages/python/rules/fixtures/ruff-pitfalls/banned/special/escapes.py");
    if !escapes.exists() {
        return;
    }
    let report: Value = serde_json::from_str(&engine_ok(&["python", escapes.to_str().unwrap()])).unwrap();
    let hand_backs = report["handBacks"].as_array().unwrap();
    assert_eq!(hand_backs.len(), 1);
    assert_eq!(hand_backs[0]["reason"], "unparsed");
}

#[test]
fn ruff_crates_and_cli_pin_stay_in_step() {
    let repo_root = Path::new(ROOT).parent().expect("repo root");
    let manifest_text = std::fs::read_to_string(Path::new(ROOT).join("Cargo.toml")).expect("Cargo.toml");
    let manifest: toml::Value = toml::from_str(&manifest_text).expect("parse Cargo.toml");
    let ruff_meta = &manifest["package"]["metadata"]["ruff"];
    let cli_version = ruff_meta["cli_version"].as_str().expect("package.metadata.ruff.cli_version");
    let crate_version = ruff_meta["crate_version"].as_str().expect("package.metadata.ruff.crate_version");
    let expected_pin = format!("={crate_version}");

    let mut dep_tables: Vec<&toml::value::Table> = Vec::new();
    for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(table) = manifest.get(key).and_then(toml::Value::as_table) {
            dep_tables.push(table);
        }
    }
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        for target in targets.values() {
            for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
                if let Some(table) = target.get(key).and_then(toml::Value::as_table) {
                    dep_tables.push(table);
                }
            }
        }
    }
    let ruff_deps: Vec<(&String, &toml::Value)> = dep_tables
        .into_iter()
        .flat_map(|table| table.iter().filter(|(name, _)| name.starts_with("ruff_")))
        .collect();
    assert!(!ruff_deps.is_empty(), "expected at least one ruff_* crate dependency");
    for (name, spec) in &ruff_deps {
        let version = spec
            .as_str()
            .or_else(|| spec.get("version").and_then(toml::Value::as_str))
            .unwrap_or("");
        assert_eq!(version, expected_pin, "{name} must be exact-pinned to {expected_pin}");
    }

    let lock_text = std::fs::read_to_string(Path::new(ROOT).join("Cargo.lock")).expect("Cargo.lock");
    let lock: toml::Value = toml::from_str(&lock_text).expect("parse Cargo.lock");
    let locked_ruff: Vec<(&str, &str)> = lock["package"]
        .as_array()
        .expect("package array")
        .iter()
        .filter_map(|pkg| {
            let name = pkg.get("name")?.as_str()?;
            let version = pkg.get("version")?.as_str()?;
            name.starts_with("ruff_").then_some((name, version))
        })
        .collect();
    assert!(locked_ruff.len() >= ruff_deps.len());
    for (name, version) in locked_ruff {
        assert_eq!(version, crate_version, "Cargo.lock {name} must match crate_version {crate_version}");
    }

    let constraints =
        std::fs::read_to_string(repo_root.join(".github/python-e2e-constraints.txt")).expect("constraints");
    let pinned_cli = constraints
        .lines()
        .find_map(|line| line.trim().strip_prefix("ruff=="))
        .expect("ruff== pin in .github/python-e2e-constraints.txt");
    assert_eq!(pinned_cli, cli_version, "CLI pin in python-e2e-constraints.txt must match Cargo.toml");

    let snapshot_text =
        std::fs::read_to_string(repo_root.join("languages/python/ruff/ruff-rules.json")).expect("ruff-rules.json");
    let snapshot: Value = serde_json::from_str(&snapshot_text).expect("parse ruff-rules.json");
    assert_eq!(
        snapshot["version"].as_str(),
        Some(cli_version),
        "ruff-rules.json version must match Cargo.toml"
    );
}

#[test]
fn adversarial_edge_cases_fields_encodings_shown_paths_and_plugins() {
    let dir = temp_dir("adversarial");

    let slice_rule = dir.join("slice-rule.yaml");
    std::fs::write(
        &slice_rule,
        "id: lower-slice\nlanguage: python\nmessage: lower\nmatch:\n  pattern: $X[1:]\n",
    )
    .unwrap();
    let try_rule = dir.join("try-rule.yaml");
    std::fs::write(
        &try_rule,
        "id: try-else\nlanguage: python\nmessage: try-else\nmatch:\n  pattern: |\n    try:\n        $A\n    except $E:\n        $H\n    else:\n        $B\n",
    )
    .unwrap();
    let except_rule = dir.join("except-rule.yaml");
    std::fs::write(
        &except_rule,
        "id: bare-pass-except\nlanguage: python\nmessage: except\nmatch:\n  pattern: |\n    except $E:\n        pass\n",
    )
    .unwrap();
    let sample = dir.join("slots.py");
    std::fs::write(
        &sample,
        "a = x[1:]\nb = x[:1]\nc = x[::1]\ntry:\n    do_work()\nexcept KeyError:\n    handle()\nfinally:\n    cleanup()\ntry:\n    do_work()\nexcept ValueError:\n    pass\nelse:\n    ok()\n",
    )
    .unwrap();

    let report: Value = serde_json::from_str(&engine_ok(&[
        "python",
        sample.to_str().unwrap(),
        "--custom-rules",
        slice_rule.to_str().unwrap(),
        "--custom-rules",
        try_rule.to_str().unwrap(),
        "--custom-rules",
        except_rule.to_str().unwrap(),
    ]))
    .unwrap();
    let rules_hit: Vec<(&str, u64)> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["rule"].as_str().unwrap(), f["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        rules_hit,
        vec![
            ("custom/lower-slice", 1),
            ("custom/try-else", 10),
            ("custom/bare-pass-except", 12),
        ]
    );

    let plugin_rule = dir.join("plugin.yaml");
    std::fs::write(
        &plugin_rule,
        "id: bad-plugin\nlanguage: python\nmessage: nope\nplugin: missing.wasm\nmatch:\n  kind: Call\n",
    )
    .unwrap();
    let check_plugin = run_engine(&["check-rules", plugin_rule.to_str().unwrap()]);
    assert!(!check_plugin.status.success());

    let shown_rule = dir.join("shown.yaml");
    std::fs::write(
        &shown_rule,
        "id: no-eval-prod\nlanguage: python\nmessage: no eval\nfiles:\n  exclude:\n    - '**/tests/*.py'\nmatch:\n  pattern: eval($X)\n",
    )
    .unwrap();
    let real_file = dir.join("opaque.py");
    std::fs::write(&real_file, "eval('1')\n").unwrap();
    let list_file = dir.join("list.tsv");
    std::fs::write(&list_file, format!("{}\tpkg/tests/opaque.py\n", real_file.display())).unwrap();
    let shown_report: Value = serde_json::from_str(&engine_ok(&[
        "python",
        "--files",
        list_file.to_str().unwrap(),
        "--custom-rules",
        shown_rule.to_str().unwrap(),
    ]))
    .unwrap();
    assert_eq!(shown_report["findings"].as_array().unwrap().len(), 0);

    let pep263_ok = dir.join("pep263_code_line1.py");
    std::fs::write(&pep263_ok, "x = '# coding: nonexistent_xyz'\n").unwrap();
    let bom_ok = dir.join("bom_utf8_underscore.py");
    std::fs::write(&bom_ok, b"\xef\xbb\xbf# coding: utf_8\nx = 1\n").unwrap();
    let pep263_bad = dir.join("pep263_line2_after_code.py");
    std::fs::write(&pep263_bad, b"x = 1\n# coding: latin-1\ny = '\xe9'\n").unwrap();
    let latin1 = dir.join("latin1_tree.py");
    std::fs::write(&latin1, b"# coding: latin-1\ncaf\xe9 = 1\n").unwrap();

    let enc_report: Value = serde_json::from_str(&engine_ok(&[
        "python",
        pep263_ok.to_str().unwrap(),
        bom_ok.to_str().unwrap(),
        pep263_bad.to_str().unwrap(),
        latin1.to_str().unwrap(),
    ]))
    .unwrap();
    let hand_backs = enc_report["handBacks"].as_array().unwrap();
    assert_eq!(hand_backs.len(), 1);
    assert!(hand_backs[0]["file"].as_str().unwrap().ends_with("pep263_line2_after_code.py"));

    let tree_out = engine_ok(&["tree", "--language", "python", latin1.to_str().unwrap()]);
    assert!(tree_out.contains("café"), "tree should decode PEP 263 latin-1: {tree_out}");

    let _ = std::fs::remove_dir_all(&dir);
}

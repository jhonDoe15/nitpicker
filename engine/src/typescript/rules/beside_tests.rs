use super::{answer, ask};
use crate::typescript::rules::{Listed, Reported, lint_files, selected};
use std::fs;
use std::path::Path;

const TEXTS: [(&str, &str); 4] = [
    (
        "both.ts",
        "export const area = (side: number) => (side === 0 ? null : side * 42);\n",
    ),
    ("beside.ts", "export const wait = (turns: number) => turns * 1337;\n"),
    ("broken.ts", "export const = ;\n"),
    ("off.ts", "export const off = (turns: number) => turns * 99;\n"),
];

const BAN: &str = r#"no-null.bans=[["null-literal","none"]]"#;

fn listed(root: &Path, named: &[&str], settings: &[&str]) -> Vec<Listed> {
    let listed = |name: &&str| Listed {
        path: root.join(name).to_string_lossy().into_owned(),
        display: format!("src/{name}"),
        settings: settings.iter().map(|setting| (*setting).into()).collect(),
    };
    named.iter().map(listed).collect()
}

#[test]
fn a_second_lint_gets_the_answer_of_a_call_of_its_own() {
    let root = std::env::temp_dir().join(format!("nitpicker-beside-{}", std::process::id()));
    fs::create_dir_all(&root).expect("folder");
    for (name, text) in TEXTS {
        fs::write(root.join(name), text).expect("file");
    }
    let wanted = || {
        let mut files = listed(&root, &["both.ts", "beside.ts", "broken.ts"], &[]);
        files.extend(listed(&root, &["off.ts"], &["rules=no-null"]));
        files
    };
    let names = ["no-magic-numbers".to_string()];
    let alone = lint_files(&wanted(), &selected(Some(&names)), None);

    ask(wanted(), &names).expect("a second lint");
    let main = lint_files(
        &listed(&root, &["both.ts", "broken.ts", "off.ts"], &[BAN]),
        &selected(Some(&["no-null".to_string()])),
        None,
    );
    let beside = answer();
    fs::remove_dir_all(&root).expect("folder");

    let rules = |findings: &[Reported]| -> Vec<String> {
        let row = |found: &Reported| format!("{} {}", found.finding.file, found.finding.rule);
        findings.iter().map(row).collect()
    };
    assert_eq!(
        rules(&beside),
        [
            "src/beside.ts nitpicker/no-magic-numbers",
            "src/both.ts nitpicker/no-magic-numbers",
            "src/both.ts nitpicker/no-magic-numbers",
            "src/broken.ts !parse",
        ]
    );
    assert_eq!(beside, alone);
    assert_eq!(rules(&main), ["src/both.ts nitpicker/no-null", "src/broken.ts !parse"]);
}

#[test]
fn a_second_lint_names_rules_that_need_no_types() {
    assert_eq!(ask(Vec::new(), &[]), Err("names no rule"));
    let typed = crate::typescript::rules::typed::TYPED[0].0.to_string();
    assert_eq!(ask(Vec::new(), &[typed]), Err("has no types for its rules"));
}

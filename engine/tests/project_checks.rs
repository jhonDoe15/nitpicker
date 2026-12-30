use serde_json::Value;
use std::path::Path;
use std::process::Command;

const RULES: [&str; 10] = [
    "list-item-fetch",
    "stale-prop-copy",
    "lossy-json-type",
    "rescanned-stream-text",
    "unchanged-search-in-loop",
    "overwritten-optional-spread",
    "overwritten-merge",
    "no-imported-state-change",
    "unrounded-cents",
    "ignored-falsy-value",
];

const FILES: [(&str, &str); 6] = [
    ("src/settings.ts", "export const settings = { verbose: false };\n"),
    (
        "src/verbose.ts",
        "import { settings } from './settings';\nexport const beVerbose = () => {\n  settings.verbose = true;\n};\n",
    ),
    (
        "src/request.ts",
        "export function send(options: { headers?: object }) {\n  return fetch('/a', { headers: { a: 'b', \
         ...options.headers }, ...options });\n}\n",
    ),
    (
        "src/price.ts",
        "export const cents = (price: number) => Math.floor(price * 100);\n",
    ),
    (
        "src/broken.ts",
        "import { settings } from './settings';\nexport const list = [100, ...;\n",
    ),
    (
        "src/read.ts",
        "export const read = async (r: Response) => (await r.json()) as { at: Date };\n",
    ),
];

fn answered(project: &Path, command: &[&str]) -> Value {
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(command)
        .arg("--project")
        .arg(project)
        .arg("--files")
        .arg(project.join("files.txt"))
        .arg("--out")
        .arg(project.join("out.json"))
        .status()
        .expect("engine runs");
    assert!(status.success());
    let output = std::fs::read_to_string(project.join("out.json")).expect("output");
    serde_json::from_str(&output).expect("json")
}

/// What one run of `project-checks` writes for each rule.
fn answered_together(project: &Path) -> Vec<Value> {
    let text = |name: &str| project.join(name).display().to_string();
    let (files, root) = (text("files.txt"), project.display().to_string());
    let steps: Vec<String> = RULES
        .iter()
        .map(|rule| {
            serde_json::json!([
                rule,
                "--project",
                root,
                "--files",
                files,
                "--out",
                text(&format!("{rule}.json"))
            ])
            .to_string()
        })
        .collect();
    std::fs::write(project.join("steps"), steps.join("\n")).expect("steps");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["project-checks", "--steps", &text("steps"), "--out", &text("ended")])
        .status()
        .expect("engine runs");
    assert!(status.success());
    RULES
        .iter()
        .map(|rule| {
            let answer = std::fs::read_to_string(text(&format!("{rule}.json"))).expect("answer");
            serde_json::from_str(&answer).expect("json")
        })
        .collect()
}

#[test]
fn one_run_for_all_answers_what_each_check_answers_alone() {
    let project = Path::new(env!("CARGO_TARGET_TMPDIR")).join("script-checks");
    std::fs::create_dir_all(project.join("src")).expect("folder");
    for (file, text) in FILES {
        std::fs::write(project.join(file), text).expect("fixture");
    }
    let names = FILES.map(|(file, _)| file).join("\n");
    std::fs::write(project.join("files.txt"), names).expect("list");
    let together = answered_together(&project);
    let (mut findings, mut hand_backs) = (0, 0);
    for (rule, shared) in RULES.iter().zip(&together) {
        let alone = answered(&project, &[rule]);
        assert_eq!(*shared, alone, "{rule}");
        findings += alone["findings"].as_array().expect("findings").len();
        hand_backs += alone["handBacks"].as_array().expect("hand-backs").len();
    }
    assert!(
        findings >= 3 && hand_backs >= 3,
        "{findings} findings, {hand_backs} hand-backs"
    );
}

use crate::typescript::knip::workspace_plugins;
use serde_json::{Value, json};

const CI: &str = r#"on: push
jobs:
  test:
    steps:
      - uses: actions/checkout@v4
        with:
          path: repo
      - run: |
          # install first
          npm ci
          node scripts/check.js --flag "${{ matrix.os }}" \
            $HOME/x
          echo "$(npx tsx tools/version.ts)"
      - working-directory: packages/app
        run: node $GITHUB_ACTION_PATH/run.js && git status
"#;

const ACTION: &str = "runs:\n  using: node20\n  main: dist/index.js\n  post: cleanup.js\n";
const ROOT_ACTION: &str = "runs:\n  using: node20\n  pre: src/pre.js\n  main: dist/index.js\n";

fn run(name: &str, files: &[(&str, &str)], production: bool) -> (Value, String) {
    let dir = std::env::temp_dir().join(format!("knip-github-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }
    let answer = workspace_plugins(&dir, &json!({}), &json!({}), production);
    std::fs::remove_dir_all(&dir).expect("clean");
    (answer, dir.to_string_lossy().to_string())
}

fn plugin<'a>(answer: &'a Value, name: &str) -> &'a Value {
    answer["plugins"]
        .as_array()
        .expect("plugins")
        .iter()
        .find(|p| p["name"] == name)
        .expect(name)
}

fn described(list: &Value, dir: &str) -> Vec<String> {
    let list = list.as_array().expect("list");
    let text = |value: &Value| value.as_str().unwrap_or("-").replace(dir, "<ws>");
    list.iter()
        .map(|input| {
            let optional = if input["optional"] == true { " optional" } else { "" };
            let (kind, id) = (text(&input["type"]), text(&input["specifier"]));
            format!(
                "{kind}:{id} dir={} in={}{optional}",
                text(&input["dir"]),
                text(&input["containingFile"])
            )
        })
        .collect()
}

fn files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "package.json",
            r#"{"name":"fx","scripts":{"build":"tsc"},"dependencies":{"@actions/core":"1"}}"#,
        ),
        (".github/workflows/ci.yml", CI),
        (".github/actions/setup/action.yml", ACTION),
        ("action.yml", ROOT_ACTION),
    ]
}

#[test]
fn reads_workflow_steps_and_action_scripts_like_knip() {
    let (answer, dir) = run("steps", &files(), false);
    let actions = plugin(&answer, "github-actions");
    assert_eq!(actions["pending"], json!([]));
    let ci = ".github/workflows/ci.yml";
    assert_eq!(
        described(&actions["inputs"], &dir),
        [
            "entry:<ws>/.github/actions/setup/dist/index.js dir=- in=.github/actions/setup/action.yml".to_string(),
            "entry:<ws>/.github/actions/setup/cleanup.js dir=- in=.github/actions/setup/action.yml".to_string(),
            "entry:.github/actions/setup/action.yml dir=- in=-".to_string(),
            format!("binary:node dir=<ws> in={ci}"),
            format!("deferResolveEntry:../scripts/check.js dir=<ws> in={ci} optional"),
            format!("binary:tsx dir=<ws> in={ci} optional"),
            format!("deferResolveEntry:../tools/version.ts dir=<ws> in={ci} optional"),
            format!("binary:node dir=/repo in={ci}"),
            format!("deferResolveEntry:./..<ws>/.github/workflows/run.js dir=/repo in={ci} optional"),
            format!("entry:{ci} dir=- in=-"),
        ]
    );
    let action = plugin(&answer, "github-action");
    assert_eq!(
        described(&action["inputs"], &dir),
        [
            "entry:src/pre.js dir=- in=action.yml",
            "project:!dist/index.js dir=- in=action.yml",
            "entry:action.yml dir=- in=-"
        ]
    );
    assert!(
        action["inputs"]
            .as_array()
            .expect("inputs")
            .iter()
            .all(|input| input["group"] == "github-action")
    );
}

#[test]
fn marks_every_step_input_optional_in_production() {
    let (answer, dir) = run("production", &files(), true);
    let inputs = described(&plugin(&answer, "github-actions")["inputs"], &dir);
    let steps: Vec<&String> = inputs
        .iter()
        .filter(|input| input.contains("in=.github/workflows"))
        .collect();
    assert_eq!(steps.len(), 6);
    assert!(steps.iter().all(|input| input.ends_with(" optional")));
}

#[test]
fn leaves_steps_knip_would_throw_on_or_cannot_place_to_knip() {
    let steps = [
        "      - null\n      -\n",
        "      - run: 5\n",
        "      - uses: [actions/checkout@v4]\n",
        "      - working-directory: 3\n",
        "      - run: cat <(x)\n",
        "      - run: select x in a; do node x.js; done\n",
    ];
    for (index, step) in steps.iter().enumerate() {
        let workflow = format!("jobs:\n  a:\n    steps:\n{}", step.replace("      - null\n", ""));
        let files = [("package.json", "{}"), (".github/workflows/w.yml", workflow.as_str())];
        let (answer, _) = run(&format!("refused-{index}"), &files, false);
        assert_eq!(
            plugin(&answer, "github-actions")["pending"],
            json!(["config file .github/workflows/w.yml"])
        );
    }
    let workflow = "jobs:\n  a:\n    steps:\n      - working-directory: packages/a\n        run: node x.js\n";
    let files = [
        ("package.json", r#"{"workspaces":["packages/*"]}"#),
        (".github/workflows/w.yml", workflow),
    ];
    let (answer, _) = run("monorepo", &files, false);
    assert_eq!(
        plugin(&answer, "github-actions")["pending"],
        json!(["config file .github/workflows/w.yml"])
    );
}

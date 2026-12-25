//! The React rules that read other project files on the engine against what their ESLint-plugin rules report for the same
//! projects. The expected rows come from `parity/typescript-lint-expected.mts <list> <out> <rules>`. The engine leaves the
//! project-wide questions to its caller and carries them as the eighth element of a row: the rows the plugin reports are
//! the ones whose questions it answers yes.
mod lint_rows;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "react-i18next-escape-value,react-no-hydration-mismatch,react-no-literal-id-in-list-component,react-no-uncached-use-promise";
const FILES: [&str; 20] = [
    "app/src/api.ts",
    "app/src/default-list.tsx",
    "app/src/default-row.tsx",
    "app/src/inline.tsx",
    "app/src/list.tsx",
    "app/src/page.tsx",
    "app/src/profile.tsx",
    "app/src/row.tsx",
    "client-app/src/hooked.tsx",
    "client-app/src/panel.tsx",
    "hydration-app/src/exempt.tsx",
    "hydration-app/src/hooks.ts",
    "hydration-app/src/initial.tsx",
    "hydration-app/src/sidebar.tsx",
    "hydration-app/src/use-is-client.ts",
    "hydration-spa/src/panel.tsx",
    "i18n-app/src/hook.tsx",
    "i18n-app/src/trans.tsx",
    "i18n-open/src/hook.tsx",
    "i18n-open/src/settings.ts",
];

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

#[test]
fn cross_file_react_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = root.join("fixtures").join("typescript-react-cross-file");
    let lines: Vec<String> = FILES
        .iter()
        .map(|name| format!("{}\t{name}", fixtures.join(name).display()))
        .collect();
    let list = std::env::temp_dir().join(format!("nitpicker-engine-react-cross-file-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", RULES, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success());
    let found: Vec<Row> = lint_rows::rows(&output.stdout);
    let expected_file = root.join("expected").join("typescript-react-cross-file.json");
    let expected: Vec<Row> =
        serde_json::from_str(&std::fs::read_to_string(expected_file).expect("rows")).expect("json");
    let (asked, plain): (Vec<Row>, Vec<Row>) = found
        .into_iter()
        .partition(|row| row.get(7).is_some_and(|conditions| !conditions.is_null()));
    let questions: std::collections::BTreeSet<String> = asked
        .iter()
        .map(|row| row[7][0][0].as_str().unwrap_or_default().to_string())
        .collect();
    let kept: Vec<Row> = asked
        .iter()
        .map(|row| row[..7].to_vec())
        .filter(|row| expected.contains(row))
        .collect();
    let denied = asked.len() - kept.len();
    assert_eq!(
        sorted([plain.clone(), kept].concat()),
        sorted(expected),
        "plain and answered rows"
    );
    assert!(plain.iter().all(|row| row.len() == 7));
    assert_eq!(
        questions.into_iter().collect::<Vec<_>>(),
        [
            "i18next-escapes",
            "rendered-per-item-elsewhere",
            "renders-on-client",
            "server-rendered"
        ]
    );
    assert_eq!(
        denied, 3,
        "the component rendered once, the project that turns escaping off and the client-rendered project are asked about, not kept"
    );
}

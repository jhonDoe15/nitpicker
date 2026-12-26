use super::{hand_back, issues, none};
use serde_json::{Value, json};

const INDEX: (&str, &str) = ("src/index.ts", "import 'ghost';\nimport './nope';\n");

fn workspace(rest: &str) -> String {
    format!(r#"{{"name":"fixture","private":true,"main":"src/index.ts"{rest}}}"#)
}

fn reported(name: &str, config: &Value) -> Vec<String> {
    let text = workspace(r#","scripts":{"x":"nosuch"},"dependencies":{"left":"1"}"#);
    issues(name, config, &[("package.json", &text), INDEX])
}

#[test]
fn rules_that_are_off_and_ignored_files_report_nothing() {
    let all = [
        "package.json binaries nosuch",
        "package.json dependencies left",
        "src/index.ts unlisted ghost:1:8:7",
        "src/index.ts unresolved ./nope:2:8:23",
    ];
    assert_eq!(reported("all", &none()), all);
    assert_eq!(
        reported("off", &json!({ "rules": { "binaries": "off", "unlisted": "off" } })),
        [all[1], all[3]]
    );
    assert_eq!(
        reported("off-rest", &json!({ "rules": { "unresolved": "off" } })),
        all[..3]
    );
    assert_eq!(reported("ignore", &json!({ "ignore": ["src/**"] })), all[..2]);
}

#[test]
fn a_config_this_port_does_not_read_goes_back() {
    let text = workspace("");
    let of = |name: &str, config: Value| hand_back(name, &config, &[("package.json", &text), INDEX]);
    let reason = "config ignoreDependencies that is no list of texts";
    assert_eq!(of("text", json!({ "ignoreDependencies": "left" })), reason);
}

#[test]
fn a_manifest_knip_reads_otherwise_goes_back() {
    let of = |name: &str, text: &str| hand_back(name, &none(), &[("package.json", text), INDEX]);
    assert_eq!(
        of("list", &workspace(r#","dependencies":["a"]"#)),
        "dependencies of the manifest is not an object"
    );
    assert_eq!(of("broken", "{"), "package.json unreadable");
    assert_eq!(of("name", r#"{"name":1}"#), "a name of the manifest that is not text");
    let files = [("package.json", "{}"), INDEX, ("pnpm-workspace.yaml", "packages: []\n")];
    assert_eq!(hand_back("pnpm", &none(), &files), "a workspace with workspaces");
}

// A plugin's config uses the listed packages it names; the others are unlisted where the config is.
#[test]
fn packages_a_plugin_config_names_are_used() {
    let list = r#","devDependencies":{"prettier":"3","used":"1","left":"1"},"prettier":{"plugins":["used","ghost"]}"#;
    let wanted = [
        "package.json devDependencies left",
        "package.json devDependencies prettier",
        "package.json unlisted ghost",
    ];
    assert_eq!(
        issues(
            "plugin",
            &none(),
            &[("package.json", &*workspace(list)), ("src/index.ts", "")]
        ),
        wanted
    );
}

#[test]
fn a_file_a_plugin_config_names_is_unresolved_when_it_is_missing() {
    let text = workspace(r#","devDependencies":{"stylelint":"16","shared":"1"}"#);
    let stylelint = r#"{"extends":["shared"],"plugins":["./local.js","./nope.js"]}"#;
    let files = [
        ("package.json", &*text),
        ("src/index.ts", ""),
        (".stylelintrc.json", stylelint),
        ("local.js", ""),
    ];
    let wanted = [
        ".stylelintrc.json unresolved ./nope.js",
        "package.json devDependencies stylelint",
    ];
    assert_eq!(issues("plugin-file", &none(), &files), wanted);
}

//! The module, naming, dependency, API-shape, boundary, module state, literal, layout, config lookup, error check,
//! logging, path, shell command, syntax ban, placeholder, generated code, manifest, UI framework, source text,
//! positional element, tree-sitter, compiler API and temporary staging rules on fixtures, against what their
//! ESLint-plugin rules report for the same files. Each option variant of
//! `expected/typescript-module-rules.settings.tsv` lists every fixture with the settings the plugin computes for it
//! (folder casing, the nearest package.json, the validation libraries, the loggers, the configured selectors, the
//! frameworks reached through shared/); the expected rows of each variant come from running the JavaScript rules with
//! that variant's options on the fixture folder. The tree-sitter grammars of the fixture projects are kept under
//! `modules/` (git leaves `node_modules` out) and copied to `node_modules/` before the run.
mod lint_rows;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

type Row = Vec<serde_json::Value>;

const RULES: &str = "no-comments,file-name-casing,no-generic-name,no-dev-dependency-in-production,no-tri-state-boolean,no-compatibility-shim,no-singular-and-plural-prop,no-handwritten-boundary-guard,no-unvalidated-schema-field,no-module-level-mutable-state,no-repeated-string-literal,no-undefined-only-env-check,no-unknown-main-folder,no-single-folder-config-lookup,no-falsy-error-check,no-dropped-log-arguments,no-interpolated-log-message,no-unsafe-path-join,no-shell-string-command,no-promise-chain,no-default-export,no-null,no-placeholder-implementation,no-hand-quoted-generated-code,no-aggregate-package-for-one-member,no-single-shape-manifest-field,no-ui-framework-in-domain,no-keyword-regex-over-source,no-unchecked-positional-element,no-unknown-tree-sitter-field,require-tree-sitter-error-check,require-compiler-file-name,require-moved-tsconfig-type-roots,require-staged-parent-node-modules";

fn sorted(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| serde_json::to_string(row).expect("text"));
    rows
}

fn trimmed(mut row: Row) -> Row {
    while row.last().is_some_and(serde_json::Value::is_null) {
        row.pop();
    }
    row
}

fn variants(root: &Path) -> BTreeMap<String, Vec<String>> {
    let fixtures = root.join("fixtures").join("typescript-module-rules");
    let settings =
        std::fs::read_to_string(root.join("expected").join("typescript-module-rules.settings.tsv")).expect("settings");
    let mut variants: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in settings.lines().filter(|line| !line.is_empty()) {
        let (variant, listed) = line.split_once('\t').expect("variant");
        let display = listed.split('\t').next().expect("display");
        variants
            .entry(variant.to_string())
            .or_default()
            .push(format!("{}\t{listed}", fixtures.join(display).display()));
    }
    variants
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from)
        .expect("listing")
        .map(|entry| entry.expect("entry"))
    {
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn install_grammars(projects: &Path) {
    for project in std::fs::read_dir(projects)
        .expect("projects")
        .map(|entry| entry.expect("entry").path())
    {
        let modules = project.join("modules");
        if modules.is_dir() {
            copy_tree(&modules, &project.join("node_modules"));
        }
    }
}

#[test]
fn module_rules_report_what_the_eslint_rules_report() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let expected: BTreeMap<String, Vec<Row>> = serde_json::from_str(
        &std::fs::read_to_string(root.join("expected").join("typescript-module-rules.json")).expect("expected"),
    )
    .expect("json");
    install_grammars(
        &root
            .join("fixtures")
            .join("typescript-module-rules")
            .join("no-unknown-tree-sitter-field"),
    );
    let variants = variants(&root);
    assert_eq!(variants.keys().collect::<Vec<_>>(), expected.keys().collect::<Vec<_>>());
    for (variant, lines) in variants {
        let list = std::env::temp_dir().join(format!(
            "nitpicker-engine-module-rules-{variant}-{}.tsv",
            std::process::id()
        ));
        std::fs::write(&list, lines.join("\n")).expect("list");
        let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
            .args(["typescript-lint", "--rules", RULES, "--files"])
            .arg(&list)
            .output()
            .expect("engine runs");
        let _ = std::fs::remove_file(&list);
        assert!(output.status.success());
        let found: Vec<Row> = lint_rows::rows(&output.stdout).into_iter().map(trimmed).collect();
        let wanted: Vec<Row> = expected[&variant].iter().cloned().map(trimmed).collect();
        assert_eq!(sorted(found), sorted(wanted), "variant {variant}");
    }
    let reporting: std::collections::BTreeSet<&str> =
        expected.values().flatten().filter_map(|row| row[1].as_str()).collect();
    assert_eq!(
        reporting.len(),
        RULES.split(',').count(),
        "every rule reports in the fixtures"
    );
}

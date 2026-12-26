use super::super::manifest::Manifest;
use super::super::published::may_have_declarations;
use super::{hand_back, issues, workspace};
use serde_json::json;

const MANIFEST: (&str, &str) = (
    "package.json",
    r#"{"main":"src/index.ts","publishConfig":{"types":"dist/index.d.ts"}}"#,
);

#[test]
fn a_published_package_goes_back_only_with_a_declaration_file_to_read() {
    let config = json!({ "project": ["src/**"] });
    let files = [MANIFEST, ("src/index.ts", ""), ("dist/index.d.ts", "import 'ghost';")];
    assert_eq!(
        hand_back("publishes", &config, &files),
        "declaration files of a published package"
    );
    assert!(issues("publishes-nothing", &config, &files[..2]).is_empty());
}

fn may_have(name: &str, manifest: &str, declaration: &str) -> bool {
    let dir = workspace(name, &[("package.json", manifest), (declaration, "import 'ghost';")]);
    let found = may_have_declarations(&Manifest::read(&dir).expect("a manifest"), &dir);
    std::fs::remove_dir_all(&dir).expect("clean");
    found
}

#[test]
fn a_declaration_file_the_manifest_publishes_is_found() {
    let cases = [
        (r#"{"types":"dist/index.d.ts"}"#, "dist/index.d.ts"),
        (r#"{"main":"dist/index.cjs"}"#, "dist/index.d.cts"),
        (r#"{"exports":{".":{"import":"./dist/a.mjs"}}}"#, "dist/a.d.mts"),
        (r#"{"exports":{"./*":"./dist/*.js"}}"#, "dist/a.d.ts"),
        (r#"{"typesVersions":{"*":{"a":["old/a.d.ts"]}}}"#, "old/a.d.ts"),
        (
            r#"{"types":"src/index.ts","publishConfig":{"types":"dist/index.d.ts"}}"#,
            "dist/index.d.ts",
        ),
        (r#"{"types":"src/index.ts"}"#, "index.d.ts"),
    ];
    for (index, (manifest, declaration)) in cases.into_iter().enumerate() {
        assert!(
            may_have(&format!("published-{index}"), manifest, declaration),
            "{manifest}"
        );
    }
}

#[test]
fn a_declaration_file_that_is_not_published_is_no_reason_to_go_back() {
    let cases = [
        (r#"{"types":"dist/index.d.ts"}"#, "other/index.d.ts"),
        (r#"{"exports":{"./*":"./dist/*.js"}}"#, "other/a.d.ts"),
        (r#"{"types":"dist/index.d.ts","private":true}"#, "dist/index.d.ts"),
        (
            r#"{"types":"dist/index.d.ts","publishConfig":{"directory":"dist"}}"#,
            "dist/index.d.ts",
        ),
        (
            r#"{"types":"dist/index.d.ts","publishConfig":{"types":"src/index.ts"}}"#,
            "dist/index.d.ts",
        ),
    ];
    for (index, (manifest, declaration)) in cases.into_iter().enumerate() {
        assert!(
            !may_have(&format!("unpublished-{index}"), manifest, declaration),
            "{manifest}"
        );
    }
}

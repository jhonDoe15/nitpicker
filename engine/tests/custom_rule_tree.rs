//! `tree` prints the tree custom rules match against: the ESTree view for TypeScript and JavaScript, PMD 7's tree for
//! Java, as `tests/fixtures/custom-rules/tree/*.txt` lists for the files beside them.
use std::process::Command;

fn tree(args: &[&str]) -> (String, Option<i32>) {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/custom-rules/tree");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("tree")
        .args(args)
        .current_dir(folder)
        .output()
        .expect("engine");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        output.status.code(),
    )
}

fn expected(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/custom-rules/tree/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("expected")
}

#[test]
fn prints_the_estree_view_with_fields_places_and_leaf_text() {
    assert_eq!(tree(&["sample.tsx"]), (expected("sample.tsx.txt"), Some(0)));
}

#[test]
fn prints_the_pmd_tree_with_written_attributes() {
    assert_eq!(
        tree(&["--language", "java", "Sample.java"]),
        (expected("Sample.java.txt"), Some(0))
    );
    assert_eq!(tree(&["Sample.java"]), (expected("Sample.java.txt"), Some(0)));
}

#[test]
fn an_unknown_language_or_no_file_is_a_usage_error() {
    assert_eq!(tree(&["--language", "kotlin", "Sample.java"]).1, Some(2));
    assert_eq!(tree(&[]).1, Some(2));
    assert_eq!(tree(&["missing.ts"]).1, Some(2));
}

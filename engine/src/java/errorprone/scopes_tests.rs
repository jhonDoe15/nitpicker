//! Symbol lookups share the file's local scopes: a 36,000-line Kafka test spent 685 s rebuilding them per mock reference.
use super::{ErrorProne, JavaProject};
use crate::engine::runner::{collect_files, parse, project_outline};
use crate::engine::{Language, Options};
use crate::java::Java;
use crate::java::javac::locals::BUILT;
use std::path::{Path, PathBuf};

fn source(uses: usize) -> String {
    let stubbing = "    when(first.hashCode()).thenReturn(1);\n".repeat(uses);
    let head = "package e;\n\nimport static org.mockito.Mockito.mock;\nimport static org.mockito.Mockito.when;\n\n";
    format!(
        "{head}class ScopesShared {{\n  void run() {{\n    Object first = mock(Object.class);\n{stubbing}  }}\n}}\n"
    )
}

fn builds(uses: usize) -> usize {
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-engine-scopes-{}-{uses}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("e")).expect("dir");
    let file = root.join("e/ScopesShared.java");
    std::fs::write(&file, source(uses)).expect("write");
    let mockito = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/errorprone/org/mockito");
    let mut paths = collect_files(&[mockito], &Java);
    paths.push(file.clone());
    let outlines: Vec<_> = paths
        .iter()
        .filter_map(|path| project_outline(parse(path, &Java)?, &Java))
        .collect();
    let project = Java.project(&outlines, &Options::default(), true);
    let project = project.downcast_ref::<JavaProject>().expect("Java project");
    let parsed = parse(&file, &Java).expect("parsed");
    let mut found = Vec::new();
    BUILT.with(|built| built.set(0));
    ErrorProne::check_selected(&parsed, project, None, &mut found);
    let _ = std::fs::remove_dir_all(&root);
    BUILT.with(std::cell::Cell::get)
}

#[test]
fn many_symbol_lookups_build_the_scopes_as_often_as_few() {
    let few = builds(2);
    assert!(few >= 1, "the unused mock's fix asks for symbols");
    assert_eq!(builds(400), few);
}

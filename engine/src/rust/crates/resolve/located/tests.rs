use crate::engine::source::SourceFile;
use crate::rust::rules::crates::model_of;
use std::path::Path;
use std::rc::Rc;

fn fixture(relative: &str) -> SourceFile {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rust/crates/workspace")
        .join(relative);
    crate::engine::runner::parse(&path, &crate::rust::Rust).expect("parse")
}

#[test]
fn a_file_is_placed_once_however_many_rules_ask() {
    let file = fixture("crates/app/src/main.rs");
    let first = model_of(&file).located;
    assert!(first.home.is_some());
    for _ in 0..3 {
        assert!(Rc::ptr_eq(&first, &model_of(&file).located));
    }
}

#[test]
fn another_file_is_placed_on_its_own() {
    let (main, library) = (fixture("crates/app/src/main.rs"), fixture("crates/core-lib/src/lib.rs"));
    let name = |file: &SourceFile| {
        model_of(file)
            .located
            .package
            .as_ref()
            .map(|package| package.name.clone())
    };
    assert_eq!(name(&main).as_deref(), Some("app"));
    assert_eq!(name(&library).as_deref(), Some("core-lib"));
    assert_eq!(name(&main).as_deref(), Some("app"));
}

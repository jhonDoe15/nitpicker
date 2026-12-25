use super::binding;
use crate::engine::source::SourceFile;
use crate::rust::bindings::Hint;
use crate::rust::rules::support::View;
use std::path::Path;

fn in_package(relative: &str, text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(relative)
        .to_string_lossy()
        .into_owned();
    SourceFile {
        path,
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

const IMPORTS: &str = r#"
use tokio::sync::Mutex;
use std::sync::Mutex as M;
struct Shared { state: Mutex<u8>, other: M<u8> }
impl Shared {
    async fn run(&self) {
        let held = self.state.lock().await;
        let aliased = self.other.lock().unwrap();
    }
}
"#;

#[test]
fn types_carry_the_paths_their_imports_name() {
    let source = in_package("tests/fixtures/rust/crates/workspace/crates/app/src/main.rs", IMPORTS);
    let view = View::of(&source);
    let facts = view.bindings();
    assert_eq!(binding(&facts, "held", 0).hint, Hint::Guard);
    assert_eq!(binding(&facts, "aliased", 0).hint, Hint::Guard);
}

#[test]
fn a_glob_the_model_cannot_read_leaves_the_type_as_written() {
    let source = in_package("src/a.rs", "use unknown::*;\nfn f(state: &Mutex<u8>) {}\n");
    let view = View::of(&source);
    assert_eq!(
        binding(&view.bindings(), "state", 0).hint,
        Hint::Written("&Mutex<u8>".into())
    );
}

#[test]
fn a_field_is_not_read_from_a_local_struct_another_crate_shadows_by_name() {
    let text = "use elsewhere::State as Remote;\nstruct State { m: std::sync::Mutex<u8> }\n\
        fn f(r: &Remote, own: &State) { let other = r.m.lock(); let mine = own.m.lock(); }\n";
    let source = in_package("src/a.rs", text);
    let view = View::of(&source);
    let facts = view.bindings();
    assert_eq!(binding(&facts, "other", 0).hint, Hint::Unknown);
    assert_eq!(binding(&facts, "mine", 0).hint, Hint::Guard);
}

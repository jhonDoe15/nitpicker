use super::{binding, node};
use crate::engine::source::SourceFile;
use crate::rust::bindings::{BodyKind, Guard, Hint};
use crate::rust::rules::support::View;
use std::path::Path;

fn in_package(relative: &str, text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative).to_string_lossy().into_owned();
    SourceFile { path, text: text.to_string(), tree, names: Default::default(), lone_returns: Vec::new(), above: Default::default(), patterns: Default::default() }
}

const IMPORTS: &str = r#"
use tokio::sync::Mutex;
use std::sync::Mutex as M;
struct Shared { state: Mutex<u8>, other: M<u8> }
impl Shared {
    async fn run(&self) {
        let held = self.state.lock().await;
        let aliased = self.other.lock().unwrap();
        self.state.lock().await;
    }
}
"#;

#[test]
fn types_carry_the_paths_their_imports_name() {
    let source = in_package("tests/fixtures/rust/crates/workspace/crates/app/src/main.rs", IMPORTS);
    let view = View::of(&source);
    let facts = view.bindings();
    let guard = |of: &str| Hint::Guard(Guard::Mutex, of.into());
    assert_eq!(binding(&facts, "held", 0).hint, guard("tokio::sync::Mutex<u8>"));
    assert_eq!(binding(&facts, "aliased", 0).hint, guard("std::sync::Mutex<u8>"));
    assert_eq!(facts.temporaries()[0].of, "tokio::sync::Mutex<u8>");
}

#[test]
fn a_glob_the_model_cannot_read_leaves_the_type_as_written() {
    let source = in_package("src/a.rs", "use unknown::*;\nfn f(state: &Mutex<u8>) {}\n");
    let view = View::of(&source);
    assert_eq!(binding(&view.bindings(), "state", 0).hint, Hint::Written("&Mutex<u8>".into()));
}

#[test]
fn imported_bare_calls_hand_their_closures_off() {
    let text = "use std::thread::spawn;\nuse tokio::task::spawn_blocking as away;\n\
        async fn f() { spawn(|| one()); away(|| two()); }\nasync fn g(spawn: fn(fn())) { spawn(|| three()); }\n";
    let source = in_package("src/a.rs", text);
    let view = View::of(&source);
    let facts = view.bindings();
    let runs = |call: &str| facts.runs_in(node(&view, "call_expression", call)).map(|body| body.kind);
    assert_eq!(runs("one()"), Some(BodyKind::Blocking));
    assert_eq!(runs("two()"), Some(BodyKind::Blocking));
    assert_eq!(runs("three()"), Some(BodyKind::AsyncFn));
}

const SCRUTINEE: &str = "fn f(m: &std::sync::Mutex<u8>) { if let Some(x) = m.lock().unwrap().take() {} else {} }\n";

#[test]
fn the_edition_of_the_crate_decides_how_long_if_let_temporaries_live() {
    let ends = |relative: &str| {
        let source = in_package(relative, SCRUTINEE);
        let view = View::of(&source);
        view.bindings().temporaries()[0].live.end
    };
    let whole = SCRUTINEE.find(" }\n").unwrap_or_default();
    let block = SCRUTINEE.find(" else").unwrap_or_default();
    assert_eq!(ends("tests/fixtures/rust/crates/workspace/crates/core-lib/src/lib.rs"), whole);
    assert_eq!(ends("tests/fixtures/rust/crates/workspace/crates/old/src/lib.rs"), whole);
    assert_eq!(ends("src/a.rs"), block);
}

#[test]
fn a_field_is_not_read_from_a_local_struct_another_crate_shadows_by_name() {
    let text = "use elsewhere::State as Remote;\nstruct State { m: std::sync::Mutex<u8> }\n\
        fn f(r: &Remote, own: &State) { let other = r.m.lock(); let mine = own.m.lock(); }\n";
    let source = in_package("src/a.rs", text);
    let view = View::of(&source);
    let facts = view.bindings();
    assert_eq!(binding(&facts, "other", 0).hint, Hint::Unknown);
    assert_eq!(binding(&facts, "mine", 0).hint.guard(), Some(Guard::Mutex));
}

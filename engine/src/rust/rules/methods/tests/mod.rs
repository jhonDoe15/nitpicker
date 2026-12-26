use super::{Facts, Index, called};
use crate::rust::context::Listed;
use crate::rust::rules::support::View;

fn runs(name: &str, sources: &[(&str, &str)]) -> Vec<String> {
    let root = std::env::temp_dir().join(format!("nitpicker-methods-{}-{name}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).expect("folder");
    let manifest =
        "[package]\nname = \"demo\"\nedition = \"2021\"\n[dependencies]\nactix-web = \"4\"\naxum = \"0.8\"\n";
    std::fs::write(root.join("Cargo.toml"), manifest).expect("manifest");
    for (path, text) in sources {
        std::fs::write(root.join(path), text).expect("source");
    }
    let listed: Vec<Listed> = sources
        .iter()
        .map(|(path, _)| Listed::new(root.join(path), path.to_string()))
        .collect();
    let files: Vec<_> = listed.iter().map(|one| one.file().expect("tree")).collect();
    let facts: Vec<_> = files.iter().map(|file| Facts::of(file)).collect();
    let index = Index::of(facts.iter());
    let mut found = Vec::new();
    for file in files {
        let view = View::of(file);
        for call in view.all().filter(|node| view.kind(*node) == "call_expression") {
            if view.text(call).ends_with(".name(1)") {
                let named = called(&view, call).and_then(|name| index.resolve(&name));
                found.push(named.unwrap_or_else(|| "none".to_string()));
            }
        }
    }
    std::fs::remove_dir_all(&root).ok();
    found
}

const STORE: &str = "
pub struct Store { pool: u8 }
impl Store {
    pub fn new(pool: u8) -> Self { Store { pool } }
    pub fn open(pool: u8) -> Result<Store, String> { Ok(Store { pool }) }
    pub fn name(&self, id: u8) -> String { String::new() }
}
";

fn both(name: &str, using: &str) -> Vec<String> {
    let lib = format!("mod store;\nuse std::sync::Arc;\nuse store::Store;\n{using}");
    runs(name, &[("src/lib.rs", &lib), ("src/store.rs", STORE)])
}

const FOUND: &str = "demo::store::Store::name";

#[test]
fn a_method_on_a_value_whose_type_is_written() {
    let forms = [
        "fn f(s: &Store) { s.name(1); }",
        "fn f(s: Arc<Store>) { s.name(1); }",
        "fn f(s: &mut Box<Store>) { s.clone().name(1); }",
        "fn f() { let s = Store::new(1); s.name(1); }",
        "fn f() { let s = Arc::new(Store::new(1)); s.name(1); }",
        "fn f() { let s = Store { pool: 1 }; let t = &s; t.name(1); }",
        "fn f() { let s = Store::open(1).unwrap(); s.name(1); }",
        "fn f() -> Result<(), String> { let s = Store::open(1)?; s.name(1); Ok(()) }",
        "fn f() { if let Ok(s) = Store::open(1) { s.name(1); } }",
        "fn f(s: Option<Store>) { if let Some(s) = s { println!(\"{}\", s.name(1)); } }",
        "struct Names { store: Arc<Store> }\nimpl Names { fn f(&self) { self.store.name(1); } }",
        "struct Names { store: Store }\nfn f(n: &Names) { let s = &n.store; s.name(1); }",
        "struct Names(Store);\nimpl Names { fn f(&self) { self.0.name(1); } }",
        "struct App { s: Store }\nimpl App { fn store(&self) -> &Store { &self.s }\n fn f(&self) { \
            self.store().name(1); } }",
        "fn f(s: actix_web::web::Data<Store>) { s.name(1); }",
        "fn f(axum::extract::State(s): axum::extract::State<Arc<Store>>) { s.name(1); }",
    ];
    for (at, form) in forms.iter().enumerate() {
        assert_eq!(both(&format!("typed-{at}"), form), vec![FOUND], "{form}");
    }
}

const BEHIND: &str = "
pub trait Names { fn name(&self, id: u8) -> String; }
impl Names for Store { fn name(&self, id: u8) -> String { String::new() } }
struct Service<N: Names> { names: N }
impl<N: Names> Service<N> { fn f(&self) { self.names.name(1); } }
fn a(names: &dyn Names) { names.name(1); }
fn b(names: Arc<dyn Names + Send + Sync>) { names.name(1); }
fn c(names: impl Names) { names.name(1); }
fn d<T>(names: &T) where T: Names { names.name(1); }
";

#[test]
fn a_method_behind_a_trait_with_one_implementation() {
    let store = "struct Store;\nuse std::sync::Arc;\n";
    let tested = "#[cfg(test)]\nmod tests { struct Fake; impl super::Names for Fake { fn name(&self, id: u8) -> \
        String { String::new() } } }\n";
    let one = runs("behind", &[("src/lib.rs", &format!("{store}{BEHIND}{tested}"))]);
    assert_eq!(one, vec!["demo::Store::name"; 5]);
    let second = "struct Other;\nimpl Names for Other { fn name(&self, id: u8) -> String { String::new() } }\n";
    let two = runs("behind-two", &[("src/lib.rs", &format!("{store}{BEHIND}{second}"))]);
    assert_eq!(two, vec!["none"; 5]);
    let blanket = "impl<T: Clone> Names for T { fn name(&self, id: u8) -> String { String::new() } }\n";
    let any = runs("behind-any", &[("src/lib.rs", &format!("{store}{BEHIND}{blanket}"))]);
    assert_eq!(any, vec!["none"; 5]);
}

#[test]
fn no_answer_when_the_type_is_not_certain() {
    let forms = [
        "fn f() { let s = make(); s.name(1); }",
        "fn f() { let s = other::make(); s.name(1); }",
        "fn f(s: &other::Store) { s.name(1); }",
        "fn f<Store>(s: &Store) { s.name(1); }",
        "struct Wrap(Store);\nimpl std::ops::Deref for Wrap { type Target = Store; }\nfn f(s: &Wrap) { s.name(1); }",
        "fn f(all: &[Store]) { for s in all { s.name(1); } }",
        "fn f() { let s = IndexedArc::new(Store::new(1)); s.name(1); }",
        "fn f(s: Option<Store>) { s.name(1); }",
        "impl Store { fn name(&self) {} }\nfn f(s: &Store) { s.name(1); }",
    ];
    for (at, form) in forms.iter().enumerate() {
        assert_eq!(both(&format!("unsure-{at}"), form), vec!["none"], "{form}");
    }
}

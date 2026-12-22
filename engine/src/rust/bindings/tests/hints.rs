use super::{binding, file};
use crate::rust::bindings::hints::base;
use crate::rust::bindings::{Guard, Hint};
use crate::rust::rules::support::View;

const TYPES: &str = r#"
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
static GLOBAL: Mutex<u32> = Mutex::new(0);
struct Shared {
    state: Mutex<Vec<u8>>,
    cache: RwLock<u32>,
    cell: RefCell<u8>,
    rx: tokio::sync::watch::Receiver<u8>,
}
struct Pair(Arc<Mutex<u8>>, u32);
impl Shared {
    fn new() -> Self { todo!() }
    fn len(&self) -> usize { 0 }
    async fn load(&self) -> Vec<u8> { vec![] }
    fn work(&self, span: tracing::Span, pair: Pair, n: &'static Mutex<u8>) {
        let annotated: MutexGuard<'_, Vec<u8>> = self.state.lock().unwrap();
        let list = Vec::new();
        let map = HashMap::with_capacity(4);
        let made = Self::new();
        let size = self.len();
        let guard = self.state.lock().unwrap();
        let read = self.cache.read().unwrap();
        let write = self.cache.write().expect("poisoned");
        let cell = self.cell.borrow_mut();
        let seen = self.rx.borrow();
        let entered = span.enter();
        let inner = pair.0.lock().unwrap();
        let global = GLOBAL.lock().unwrap();
        let pinned = n.lock().unwrap();
        let items = vec![1, 2];
        let text = format!("{}", 1);
        let point = Point { x: 1 };
        let paren = (Vec::new());
        let alias = list;
        let state = &self.state;
        let through = state.lock().unwrap();
        let unknown = compute();
        let opened = File::open("a")?;
        let borrowed = &compute();
        let (left, right) = (1, 2);
        let lowered = mutex::new();
        let typed = |x: u32| x;
        let nothing = nowhere;
        let deep = compute().field;
        let positional = pair.name;
        let unstructured = map.entries;
        let count = items.len();
        let free_unwrap = unwrap(1);
        let expanded = my_macro!(1);
    }
    async fn run(&self) {
        let loaded = self.load().await;
        let pending = self.load();
        let locked = self.state.lock().await;
        let raw = self.missing;
        let awaited = compute().await;
        let polled = self.missing.await;
    }
}
mod a { pub fn twin() -> u8 { 0 } }
mod b { pub fn twin() -> u16 { 0 } }
fn free() -> u32 { 1 }
fn odd() -> Self { todo!() }
fn caller() {
    let got = free();
    let twins = twin();
    let span = info_span!("x");
    let owned = span.entered();
    let parsed = "1".parse::<u8>();
    let selfless = odd();
}
"#;

fn written(text: &str) -> Hint {
    Hint::Written(text.into())
}

fn guard(kind: Guard, of: &str) -> Hint {
    Hint::Guard(kind, of.into())
}

#[test]
fn hints_come_from_annotations_items_constructors_macros_and_lock_methods() {
    let source = file(TYPES);
    let view = View::of(&source);
    let facts = view.bindings();
    let state = "std::sync::Mutex<std::vec::Vec<u8>>";
    let cases = [
        ("annotated", written("MutexGuard<'_, std::vec::Vec<u8>>")),
        ("list", written("std::vec::Vec")),
        ("map", written("std::collections::HashMap")),
        ("made", written("Shared")),
        ("size", written("usize")),
        ("guard", guard(Guard::Mutex, state)),
        ("read", guard(Guard::Read, "std::sync::RwLock<u32>")),
        ("write", guard(Guard::Write, "std::sync::RwLock<u32>")),
        ("cell", guard(Guard::RefMut, "std::cell::RefCell<u8>")),
        ("seen", guard(Guard::WatchRef, "tokio::sync::watch::Receiver<u8>")),
        ("entered", guard(Guard::Span, "tracing::Span")),
        ("inner", guard(Guard::Mutex, "std::sync::Arc<std::sync::Mutex<u8>>")),
        ("global", guard(Guard::Mutex, "std::sync::Mutex<u32>")),
        ("pinned", guard(Guard::Mutex, "&'static std::sync::Mutex<u8>")),
        ("items", written("std::vec::Vec")),
        ("text", written("std::string::String")),
        ("point", written("Point")),
        ("paren", written("std::vec::Vec")),
        ("alias", written("std::vec::Vec")),
        ("state", written("&std::sync::Mutex<std::vec::Vec<u8>>")),
        ("through", guard(Guard::Mutex, "&std::sync::Mutex<std::vec::Vec<u8>>")),
        ("span", written("tracing::Span")),
        ("x", written("u32")),
        ("loaded", written("std::vec::Vec<u8>")),
        ("locked", guard(Guard::Mutex, state)),
        ("got", written("u32")),
        ("owned", guard(Guard::Span, "Span")),
    ];
    for (name, expected) in cases {
        assert_eq!(binding(&facts, name, 0).hint, expected, "{name}");
    }
}

#[test]
fn hints_stay_unknown_where_the_source_does_not_say() {
    let source = file(TYPES);
    let view = View::of(&source);
    let facts = view.bindings();
    let unknown = [
        "unknown", "opened", "borrowed", "left", "right", "lowered", "typed", "nothing", "deep",
        "positional", "unstructured", "count", "free_unwrap", "expanded", "pending", "raw",
        "awaited", "polled", "twins", "parsed", "selfless",
    ];
    for name in unknown {
        assert_eq!(binding(&facts, name, 0).hint, Hint::Unknown, "{name}");
    }
}

#[test]
fn written_guard_types_and_type_names_read_through_references_and_wrappers() {
    let guard_of = |text: &str| written(text).guard();
    assert_eq!(guard_of("MutexGuard<'_, T>"), Some(Guard::Mutex));
    assert_eq!(guard_of("tokio::sync::watch::Ref<'_, u8>"), Some(Guard::WatchRef));
    assert_eq!(guard_of("std::cell::Ref<'_, u8>"), Some(Guard::Ref));
    assert_eq!(guard_of("Vec<u8>"), None);
    assert_eq!(guard(Guard::Read, "RwLock<u8>").guard(), Some(Guard::Read));
    assert_eq!(Hint::Unknown.guard(), None);
    assert_eq!(base("&mut Rc<Box<parking_lot::Mutex<u8>>>"), "Mutex");
    assert_eq!(base("Vec::<u8>"), "Vec");
    assert_eq!(base("Arc"), "Arc");
}

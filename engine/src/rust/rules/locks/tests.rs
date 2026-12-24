use super::LockTakenTwice;
use crate::rust::rules::per_item::tests::run;

const HEAD: &str = "use std::sync::{Arc, Mutex, RwLock};
pub struct Store {
kind: u8, state: Mutex<Vec<u8>>, map: Arc<RwLock<u8>>, other: Mutex<u8>, inner: Inner, own: custom::Mutex,
quick: parking_lot::Mutex<u8>, pub slow: tokio::sync::RwLock<u8>, again: parking_lot::ReentrantMutex<u8>
}
mod custom { pub struct Mutex; }
pub struct Inner { state: Mutex<u8> }
pub struct Pair(Mutex<u8>, u8);
impl Store {
fn save(&self) { let state = self.state.lock().unwrap(); write(&state); }
fn flush(&self) { self.save() }
fn finish(&self, state: MutexGuard<Vec<u8>>) { drop(state); self.save() }
fn show(&self) -> u8 { *self.map.read().unwrap() }
fn fill(&self) { *self.map.write().unwrap() = 1; }
fn nested(&self) { self.inner.state.lock().unwrap().push(1); }
fn tick(&self) { *self.quick.lock() += 1; }
fn repeat(&self) { *self.again.lock(); }
fn mine(&self) { self.own.lock().unwrap(); }
async fn store(&self) { let slow = self.slow.read().await; write(&slow); }
async fn bump(&self) { *self.slow.write().await += 1; }
fn later(&self) { std::thread::spawn(move || self.state.lock().unwrap().len()); }
fn tried(&self) { if let Ok(state) = self.state.try_lock() { write(&state); } }
fn unless(&self, locked: bool) { if !locked { self.state.lock().unwrap().clear(); } }
fn asked(&self, code: u8, auth: Auth) { if code == 1 && matches!(auth, Auth::Token) { self.save(); } }
fn picked(&self, auth: Auth) { match auth { Auth::Token => self.save(), Auth::Jwt => {} } }
fn paired(&self, auth: Auth) { match (self.kind, auth) { (1, Auth::Token) => self.save(), _ => {} } }
fn equal(&self, auth: Auth) { if auth == Auth::Token { self.save(); } }
fn over(&self, count: usize) { if count > 9 { self.save(); } }
fn given(&self, state: Option<&mut Vec<u8>>) {
match state { Some(state) => state.clear(), None => self.state.lock().unwrap().clear() }
}
";

fn found(name: &str, method: &str) -> Vec<usize> {
    let manifest = "parking_lot = \"0.12\"\ntokio = \"1\"\n";
    let text = format!("{HEAD}{method}\n}}\n");
    let first = HEAD.lines().count();
    let sources = [("src/lib.rs", text.as_str())];
    let found = run(&LockTakenTwice::default(), &format!("locks-{name}"), manifest, &sources);
    found.into_iter().map(|(_, line)| line - first).collect()
}

const NONE: [usize; 0] = [];

#[test]
fn a_method_that_locks_the_held_field_is_reported_at_the_call() {
    let direct = "fn add(&self) {\nlet mut state = self.state.lock().unwrap();\nstate.push(1);\n\
        self.save();\n}";
    assert_eq!(found("direct", direct), [4]);
    let through = "fn add(&self) -> R {\nlet state = self.state.lock()?;\nif state.is_empty() {\n\
        return self.flush();\n}\n}";
    assert_eq!(found("through", through), [4]);
    let limit = "fn add(&self) {\nlet state = self.state.lock().unwrap();\nself.over(state.len());\n}";
    assert_eq!(found("limit", limit), [3]);
    let nested = "fn add(&self) {\nlet state = self.inner.state.lock().expect(\"lock\");\nself.nested();\n}";
    assert_eq!(found("nested", nested), [3]);
}

#[test]
fn a_second_lock_in_the_same_function_is_reported() {
    let same = "fn add(&self) {\nlet state = self.state.lock().unwrap();\n\
        self.state.lock().unwrap().push(state.len());\n}";
    assert_eq!(found("same", same), [3]);
}

#[test]
fn a_guard_opened_by_a_pattern_is_held_in_its_block() {
    let opened = "fn add(&self) {\nif let Ok(mut state) = self.state.lock() {\nstate.push(1);\n\
        self.save();\n}\nself.save();\n}";
    assert_eq!(found("if-let", opened), [4]);
    let early = "fn add(&self) {\nlet Ok(mut state) = self.state.lock() else { return };\n\
        state.push(1);\nself.save();\n}";
    assert_eq!(found("let-else", early), [4]);
}

#[test]
fn each_library_is_read_the_way_it_locks() {
    assert_eq!(found("parking", "fn add(&self) {\nlet quick = self.quick.lock();\nself.tick();\n}"), [3]);
    assert_eq!(
        found(
            "tokio",
            "async fn add(&self) {\nlet slow = self.slow.write().await;\n\
        self.store().await;\n}"
        ),
        [3]
    );
    assert_eq!(
        found(
            "lazy",
            "async fn add(&self) {\nlet slow = self.slow.write().await;\n\
        let later = self.store();\ndrop(slow);\nlater.await;\n}"
        ),
        NONE
    );
    assert_eq!(
        found(
            "no-wait",
            "async fn add(&self) {\nlet slow = self.slow.write();\n\
        self.store().await;\n}"
        ),
        NONE
    );
}

#[test]
fn a_read_under_a_read_is_left_alone() {
    assert_eq!(found("reads", "fn add(&self) {\nlet map = self.map.read().unwrap();\nself.show();\n}"), NONE);
    assert_eq!(
        found(
            "write-read",
            "fn add(&self) {\nlet map = self.map.write().unwrap();\n\
        self.show();\n}"
        ),
        [3]
    );
    assert_eq!(
        found(
            "read-write",
            "fn add(&self) {\nlet map = self.map.read().unwrap();\n\
        self.fill();\n}"
        ),
        [3]
    );
}

#[test]
fn a_guard_given_up_before_is_left_alone() {
    let ends = [
        ("drop", "drop(state);"),
        ("move", "consume(state);"),
        ("tuple", "let pair = (state, 1);"),
        ("struct", "let kept = Kept { state };"),
        ("closure", "let later = move || state.len();"),
        ("argument", "self.finish(state);"),
        ("branch", "if full { drop(state); }"),
        ("assigned", "state = other.lock().unwrap();"),
    ];
    for (name, end) in ends {
        let method = format!(
            "fn add(&self) {{\nlet mut state = self.state.lock().unwrap();\n\
        {end}\nself.save();\n}}"
        );
        assert_eq!(found(name, &method), NONE, "{name}");
    }
    let block = "fn add(&self) {\n{\nlet state = self.state.lock().unwrap();\n}\nself.save();\n}";
    assert_eq!(found("block", block), NONE);
    let lowered = "async fn add(&self) {\nlet slow = self.slow.write().await;\n\
        let slow = slow.downgrade();\nself.store().await;\n}";
    assert_eq!(found("lowered", lowered), NONE);
}

#[test]
fn a_borrowed_guard_stays_held() {
    for (at, used) in
        ["write(&state);", "println!(\"{}\", state.len());", "items.iter().filter(|item| state.contains(item));"]
            .iter()
            .enumerate()
    {
        let method = format!(
            "fn add(&self) {{\nlet mut state = self.state.lock().unwrap();\n\
        {used}\nself.save();\n}}"
        );
        assert_eq!(found(&format!("borrowed-{at}"), &method), [4], "{used}");
    }
}

#[test]
fn a_value_copied_out_of_the_lock_holds_nothing() {
    let copied = "fn add(&self) {\nlet state = self.state.lock().unwrap().clone();\nself.save();\n}";
    assert_eq!(found("copied", copied), NONE);
    let ignored = "fn add(&self) {\nlet _ = self.state.lock().unwrap();\nself.save();\n}";
    assert_eq!(found("ignored", ignored), NONE);
}

#[test]
fn locks_that_do_not_wait_for_themselves_are_left_alone() {
    let state = "let state = self.state.lock().unwrap();";
    let left = [
        ("other-field", state, "self.other.lock().unwrap();"),
        ("other-object", state, "other.save();"),
        ("other-owner", state, "self.inner.state.lock().unwrap();"),
        ("thread", state, "self.later();"),
        ("try", state, "self.tried();"),
        ("callback", state, "run(|| self.save());"),
        ("told", state, "self.unless(true);"),
        ("variant", state, "self.asked(1, Auth::Jwt);"),
        ("arm", state, "self.picked(Auth::Jwt);"),
        ("pair", state, "self.paired(Auth::Jwt);"),
        ("compared", state, "self.equal(Auth::Jwt);"),
        ("passed", state, "self.given(Some(&mut state));"),
        ("switched", state, "#[cfg(feature = \"x\")]\nself.save();"),
        ("reentrant", "let again = self.again.lock();", "self.repeat();"),
        ("own-type", "let own = self.own.lock().unwrap();", "self.mine();"),
    ];
    for (name, held, then) in left {
        let method = format!("fn add(&self) {{\n{held}\n{then}\n}}");
        assert_eq!(found(name, &method), NONE, "{name}");
    }
}

#[test]
fn a_method_declared_twice_is_not_guessed() {
    let twice = "fn twice(&self) { self.save() }\nfn add(&self) {\n\
        let state = self.state.lock().unwrap();\nself.twice();\n}\n}\n\
        impl Show for Store { fn twice(&self) {} ";
    assert_eq!(found("twice", twice), NONE);
}

#[test]
fn a_struct_and_its_methods_are_read_across_files() {
    let store = "use std::sync::Mutex;\npub struct Store { pub(crate) state: Mutex<u8> }\n";
    let add = "use crate::store::Store;\nimpl Store {\nfn add(&self) {\n\
        let state = self.state.lock().unwrap();\nself.save();\n}\n}\n";
    let save = "use crate::store::Store;\n\
        impl Store { pub fn save(&self) { self.state.lock().unwrap(); } }\n";
    let sources = [
        (
            "src/lib.rs",
            "mod store;\nmod add;\nmod save;\n\
        ",
        ),
        ("src/store.rs", store),
        ("src/add.rs", add),
        ("src/save.rs", save),
    ];
    let found = run(&LockTakenTwice::default(), "locks-files", "", &sources);
    assert_eq!(found, [("add.rs".to_string(), 5)]);
}

#[test]
fn a_tuple_struct_field_is_a_lock_too() {
    let pair = "}\nimpl Pair {\nfn get(&self) -> u8 { *self.0.lock().unwrap() }\nfn add(&self) {\n\
        let first = self.0.lock().unwrap();\nself.get();\n}";
    assert_eq!(found("tuple-struct", pair), [6]);
}

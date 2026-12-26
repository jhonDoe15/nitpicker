use crate::rust::rules::locks::twice::LockTakenTwice;
use crate::rust::rules::per_item::tests::run;

const HEAD: &str = "use std::sync::{Arc, Mutex, RwLock};
pub struct Store {
kind: u8, state: Mutex<Vec<u8>>, map: Arc<RwLock<u8>>, other: Mutex<u8>, inner: Inner, own: custom::Mutex,
quick: parking_lot::Mutex<u8>, pub slow: tokio::sync::RwLock<u8>, again: parking_lot::ReentrantMutex<u8>,
id: Mutex<Option<u8>>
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
fn opened(&self, state: Option<&mut Vec<u8>>) { let Some(state) = state else { return self.save() }; }
fn needed(&self, state: Option<u8>) -> Option<()> { let state = state?; self.save(); None }
fn by_ref(&self, locked: &bool) { if !*locked { self.save(); } }
fn turns(&self, more: bool) { while more { self.save(); } }
fn fixed<const LOCKED: bool>(&self) { if !LOCKED { self.save(); } }
fn worded(&self, name: &str) { if name.is_empty() { return; } self.save(); }
fn flagged(&self) { if self.kind == 1 { self.save(); } }
fn setting(&self) { let id = self.id.lock().unwrap(); write(&id); }
fn round(&self) { self.about() }
fn about(&self) { self.round(); self.save() }
fn spawned(&self) { tokio::spawn(async move { self.state.lock().unwrap().len() }); }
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
    assert_eq!(
        found(
            "parking",
            "fn add(&self) {\nlet quick = self.quick.lock();\nself.tick();\n}"
        ),
        [3]
    );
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
    assert_eq!(
        found(
            "reads",
            "fn add(&self) {\nlet map = self.map.read().unwrap();\nself.show();\n}"
        ),
        NONE
    );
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
        ("returned", "if full { return state; }"),
        ("own-macro", "release!(state);"),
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
    for (at, used) in [
        "write(&state);",
        "println!(\"{}\", state.len());",
        "items.iter().filter(|item| state.contains(item));",
    ]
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
fn a_value_opened_twice_is_no_guard() {
    for (at, value) in ["lock().unwrap().expect(\"set\")", "lock().unwrap()?", "lock().ok()"]
        .iter()
        .enumerate()
    {
        let method = format!("fn add(&self) {{\nlet id = self.id.{value};\nself.setting();\n}}");
        assert_eq!(found(&format!("opened-{at}"), &method), NONE, "{value}");
    }
    let pattern = "fn add(&self) {\nif let Some(id) = self.id.lock().unwrap() {\nself.setting();\n}\n}";
    assert_eq!(found("opened-pattern", pattern), NONE);
}

#[test]
fn every_way_to_open_a_lock_holds_it() {
    let ways = [
        "unwrap_or_else(|error| error.into_inner())",
        "map_err(|_| Failed)?",
        "context(\"locked\")?",
    ];
    for (at, way) in ways.iter().enumerate() {
        let method = format!("fn add(&self) {{\nlet id = self.id.lock().{way};\nself.setting();\n}}");
        assert_eq!(found(&format!("way-{at}"), &method), [3], "{way}");
    }
}

#[test]
fn a_choice_the_caller_does_not_settle_is_reported() {
    let state = "let state = self.state.lock().unwrap();";
    for (name, call) in [
        ("flag", "self.flagged();"),
        ("name", "self.worded(name);"),
        ("cycle", "self.round();"),
        ("same", "if self.kind == 1 { self.flagged(); }"),
    ] {
        assert_eq!(
            found(name, &format!("fn add(&self) {{\n{state}\n{call}\n}}")),
            [3],
            "{name}"
        );
    }
}

#[test]
fn test_code_is_left_alone() {
    let body = "impl Store {\nfn add(&self) {\nlet state = self.state.lock().unwrap();\nself.save();\n}\n}";
    let inner = format!("}}\n#[cfg(test)]\nmod tests {{\nuse super::Store;\n{body}");
    assert_eq!(found("test-module", &inner), NONE);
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
        ("let-else", state, "self.opened(Some(&mut state));"),
        ("tried", state, "self.needed(None);"),
        ("by-ref", state, "self.by_ref(&true);"),
        ("while", state, "self.turns(false);"),
        ("constant", state, "self.fixed::<true>();"),
        ("literal", state, "self.worded(\"\");"),
        ("same-flag", state, "if self.kind != 1 { self.flagged(); }"),
        ("other-branch", state, "if self.kind == 1 {} else { self.flagged(); }"),
        ("task", state, "self.spawned();"),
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
fn a_file_that_names_no_lock_is_still_followed() {
    let sources = [
        ("src/lib.rs", "mod store;\nmod pass;\nmod show;\n"),
        (
            "src/store.rs",
            "use std::sync::RwLock;\npub struct Store { pub map: RwLock<u8> }\nimpl Store {\n\
        fn add(&self) {\nlet map = self.map.write().unwrap();\nself.pass();\n}\n}\n",
        ),
        (
            "src/pass.rs",
            "use crate::store::Store;\nimpl Store { pub fn pass(&self) { self.show(); } }\n",
        ),
        (
            "src/show.rs",
            "use crate::store::Store;\n\
        impl Store { pub fn show(&self) -> u8 { *self.map.read().unwrap() } }\n",
        ),
    ];
    let found = run(&LockTakenTwice::default(), "locks-passed", "", &sources);
    assert_eq!(found, [("store.rs".to_string(), 6)]);
}

#[test]
fn a_tuple_struct_field_is_a_lock_too() {
    let pair = "}\nimpl Pair {\nfn get(&self) -> u8 { *self.0.lock().unwrap() }\nfn add(&self) {\n\
        let first = self.0.lock().unwrap();\nself.get();\n}";
    assert_eq!(found("tuple-struct", pair), [6]);
}

use crate::rust::rules::locks::order::OppositeLockOrder;
use crate::rust::rules::per_item::tests::{messages, run};

const HEAD: &str = "use std::sync::{Arc, Mutex, RwLock};
pub struct Pool {
jobs: Mutex<Vec<u8>>, workers: Mutex<Vec<u8>>, names: RwLock<u8>, sizes: RwLock<u8>, gate: Mutex<()>,
slow: tokio::sync::Mutex<u8>, late: tokio::sync::RwLock<u8>, own: custom::Mutex
}
mod custom { pub struct Mutex; }
impl Pool {
fn count(&self) -> usize { self.workers.lock().unwrap().len() }
fn total(&self) -> usize { self.count() }
fn maybe(&self, all: bool) { if all { self.workers.lock().unwrap().clear(); } }
";

fn found(name: &str, methods: &str) -> Vec<usize> {
    let text = format!("{HEAD}{methods}\n}}\n");
    let first = HEAD.lines().count();
    let sources = [("src/lib.rs", text.as_str())];
    let found = run(
        &OppositeLockOrder::default(),
        &format!("order-{name}"),
        "tokio = \"1\"\n",
        &sources,
    );
    found.into_iter().map(|(_, line)| line - first).collect()
}

fn both(name: &str, one: [&str; 2], other: [&str; 2]) -> Vec<usize> {
    let method = |name: &str, [first, second]: [&str; 2]| format!("fn {name}(&self) {{\n{first}\n{second}\n}}\n");
    found(name, &(method("one", one) + &method("other", other)))
}

const NONE: [usize; 0] = [];
const JOBS: &str = "let jobs = self.jobs.lock().unwrap();";
const WORKERS: &str = "let workers = self.workers.lock().unwrap();";

#[test]
fn two_methods_that_lock_in_opposite_orders_are_reported_once() {
    assert_eq!(both("direct", [JOBS, WORKERS], [WORKERS, JOBS]), [7]);
    assert_eq!(both("call", [JOBS, "self.count();"], [WORKERS, JOBS]), [7]);
    assert_eq!(both("calls", [JOBS, "self.total();"], [WORKERS, JOBS]), [7]);
    assert_eq!(
        both(
            "temporary",
            [JOBS, "self.workers.lock().unwrap().clear();"],
            [WORKERS, JOBS]
        ),
        [7]
    );
}

#[test]
fn the_order_that_fewer_methods_use_is_reported() {
    let method = |name: &str, first: &str, second: &str| format!("fn {name}(&self) {{\n{first}\n{second}\n}}\n");
    let three = method("one", JOBS, WORKERS) + &method("two", WORKERS, JOBS) + &method("three", WORKERS, JOBS);
    assert_eq!(found("fewer", &three), [3]);
}

#[test]
fn one_order_everywhere_is_left_alone() {
    assert_eq!(both("same", [JOBS, WORKERS], [JOBS, WORKERS]), NONE);
    assert_eq!(
        both("dropped", [JOBS, "drop(jobs); self.count();"], [WORKERS, JOBS]),
        NONE
    );
    assert_eq!(both("tried", [JOBS, "self.workers.try_lock();"], [WORKERS, JOBS]), NONE);
    assert_eq!(both("told", [JOBS, "self.maybe(false);"], [WORKERS, JOBS]), NONE);
    assert_eq!(both("closure", [JOBS, "run(|| self.count());"], [WORKERS, JOBS]), NONE);
}

#[test]
fn locks_that_both_sides_read_do_not_wait() {
    let (names, sizes) = (
        "let names = self.names.read().unwrap();",
        "let sizes = self.sizes.read().unwrap();",
    );
    let (rename, resize) = (
        "let names = self.names.write().unwrap();",
        "let sizes = self.sizes.write().unwrap();",
    );
    assert_eq!(both("reads", [names, sizes], [sizes, names]), NONE);
    assert_eq!(both("one-write", [names, resize], [sizes, names]), NONE);
    assert_eq!(both("same-side", [names, resize], [resize, rename]), [7]);
    assert_eq!(both("read-write", [names, resize], [sizes, rename]), [7]);
}

#[test]
fn a_common_outer_lock_keeps_the_methods_apart() {
    let gated = |lock: &str| format!("let gate = self.gate.lock().unwrap();\n{lock}");
    assert_eq!(both("gate", [&gated(JOBS), WORKERS], [&gated(WORKERS), JOBS]), NONE);
    assert_eq!(both("one-gate", [&gated(JOBS), WORKERS], [WORKERS, JOBS]), [8]);
}

#[test]
fn a_helper_that_is_always_called_under_an_outer_lock_is_kept_apart() {
    let method = |name: &str, body: &str| format!("fn {name}(&self) {{\n{body}\n}}\n");
    let gate = "let gate = self.gate.lock().unwrap();";
    let helpers = method("one", &format!("{JOBS}\n{WORKERS}")) + &method("two", &format!("{WORKERS}\n{JOBS}"));
    let under = method("run", &format!("{gate}\nself.one();\nself.two();"));
    assert_eq!(found("helpers", &format!("{helpers}{under}")), NONE);
    let beside = method("skip", "self.two();");
    assert_eq!(found("helper-beside", &format!("{helpers}{under}{beside}")), [7]);
    let open = helpers.replace("fn two", "pub fn two");
    assert_eq!(found("helper-open", &format!("{open}{under}")), [7]);
}

#[test]
fn a_helper_that_only_exclusive_methods_call_is_left_alone() {
    let method = |head: &str, body: &str| format!("{head} {{\n{body}\n}}\n");
    let pair = method("fn one(&self)", &format!("{JOBS}\n{WORKERS}"))
        + &method("fn two(&self)", &format!("{WORKERS}\n{JOBS}"));
    let alone = method("pub fn run(&mut self)", "self.step();") + &method("fn step(&self)", "self.two();");
    assert_eq!(found("exclusive", &format!("{pair}{alone}")), NONE);
    let shared = method("pub fn look(&self)", "self.step();");
    assert_eq!(found("exclusive-or-shared", &format!("{pair}{alone}{shared}")), [7]);
    let gate = "let gate = self.gate.lock().unwrap();";
    let gated = method("pub fn look(&self)", &format!("{gate}\nself.one();\nself.two();"));
    let mutable = method("pub fn run(&mut self)", "self.one();\nself.two();");
    assert_eq!(found("exclusive-or-gated", &format!("{pair}{gated}{mutable}")), NONE);
}

#[test]
fn a_lock_that_is_already_held_is_no_order() {
    let twice = format!("fn one(&self) {{\n{WORKERS}\n{JOBS}\nself.count();\n}}");
    assert_eq!(found("twice", &twice), NONE);
    let stuck = "fn both(&self) {\nlet workers = self.workers.lock().unwrap();\nself.jobs.lock().unwrap();\n}\n";
    let caller = format!("{stuck}fn one(&self) {{\n{JOBS}\nself.both();\n}}");
    assert_eq!(found("stuck", &caller), NONE);
}

#[test]
fn code_that_runs_alone_is_left_alone() {
    let start = format!("fn initialize(&self) {{\n{JOBS}\n{WORKERS}\n}}\nfn other(&self) {{\n{WORKERS}\n{JOBS}\n}}");
    assert_eq!(found("start", &start), NONE);
    let browser = "fn window(&self) { web_sys::window(); }";
    let methods = format!("fn one(&self) {{\n{JOBS}\n{WORKERS}\n}}\nfn other(&self) {{\n{WORKERS}\n{JOBS}\n}}\n");
    assert_eq!(found("browser", &format!("{methods}{browser}")), NONE);
}

#[test]
fn a_method_that_owns_or_borrows_self_alone_is_left_alone() {
    for (name, receiver) in [("mutable", "&mut self"), ("owned", "self")] {
        let methods =
            format!("fn one({receiver}) {{\n{JOBS}\n{WORKERS}\n}}\nfn other(&self) {{\n{WORKERS}\n{JOBS}\n}}");
        assert_eq!(found(name, &methods), NONE, "{receiver}");
    }
    let shared =
        format!("fn one(self: Arc<Self>) {{\n{JOBS}\n{WORKERS}\n}}\nfn other(&self) {{\n{WORKERS}\n{JOBS}\n}}");
    assert_eq!(found("arc", &shared), [7]);
}

#[test]
fn tokio_locks_count_when_they_are_awaited() {
    let method = |name: &str, first: &str, second: &str| format!("async fn {name}(&self) {{\n{first}\n{second}\n}}\n");
    let (slow, late) = (
        "let slow = self.slow.lock().await;",
        "let late = self.late.write().await;",
    );
    assert_eq!(
        found("tokio", &(method("one", slow, late) + &method("two", late, slow))),
        [3]
    );
    let lazy = "let slow = self.slow.lock();";
    assert_eq!(
        found("lazy", &(method("one", slow, late) + &method("two", late, lazy))),
        NONE
    );
}

#[test]
fn a_lock_of_an_unknown_type_is_left_alone() {
    let own = "let own = self.own.lock().unwrap();";
    assert_eq!(both("unknown", [JOBS, own], [own, JOBS]), NONE);
}

#[test]
fn methods_in_two_files_are_compared() {
    let pool = "use std::sync::Mutex;\npub struct Pool { pub jobs: Mutex<u8>, pub workers: Mutex<u8> }\n";
    let file = |first: &str, second: &str, name: &str| {
        format!("use crate::pool::Pool;\nimpl Pool {{\npub fn {name}(&self) {{\n{first}\n{second}\n}}\n}}\n")
    };
    let (one, other) = (file(JOBS, WORKERS, "one"), file(WORKERS, JOBS, "other"));
    let sources = [
        ("src/lib.rs", "mod pool;\nmod one;\nmod other;\n"),
        ("src/pool.rs", pool),
        ("src/one.rs", one.as_str()),
        ("src/other.rs", other.as_str()),
    ];
    let found = run(&OppositeLockOrder::default(), "order-files", "", &sources);
    assert_eq!(found, [("other.rs".to_string(), 5)]);
}

fn helpers() -> String {
    format!("fn one(&self) {{\n{JOBS}\n{WORKERS}\n}}\nfn two(&self) {{\n{WORKERS}\n{JOBS}\n}}\n")
}

#[test]
fn every_call_of_a_helper_counts_where_it_stands() {
    let gate = "let gate = self.gate.lock().unwrap();";
    let kept = [
        (
            "under-test",
            "pub fn run(&mut self, x: bool) { if x { self.one(); self.two(); } }".to_string(),
        ),
        (
            "in-closure",
            "pub fn run(&mut self) { list.iter().for_each(|_| { self.one(); self.two(); }); }".to_string(),
        ),
        (
            "by-type",
            "pub fn run(&mut self) { Self::one(self); Self::two(self); }".to_string(),
        ),
        (
            "gated-test",
            format!("pub fn run(&self, x: bool) {{ {gate} if x {{ self.one(); self.two(); }} }}"),
        ),
        (
            "two-deep",
            format!("pub fn run(&self) {{ {gate} self.mid(); }}\nfn mid(&self) {{ self.one(); self.two(); }}"),
        ),
        (
            "asked",
            "pub fn run(&self) { match *self.gate.lock().unwrap() { () => { self.one(); self.two(); } } }".into(),
        ),
        (
            "named",
            "pub fn run(&self) { let _held = self.enter(); self.one(); self.two(); }".to_string(),
        ),
        (
            "matched",
            "pub fn run(&self) { let held = match self.gate.lock() { Ok(g) => g, Err(e) => e.into_inner() };\n\
        self.one(); self.two(); }"
                .to_string(),
        ),
    ];
    for (name, caller) in kept {
        assert_eq!(found(name, &format!("{}{caller}", helpers())), NONE, "{name}");
    }
    let beside = [
        ("open-test", "pub fn run(&self, x: bool) { if x { self.two(); } }"),
        ("spawned", "pub fn run(&self) { scope.spawn(|| self.two()); }"),
        (
            "copied",
            "pub fn run(&self) { let this = self.clone(); std::thread::spawn(move || this.two()); }",
        ),
    ];
    let gated = format!("pub fn all(&self) {{ {gate} self.one(); self.two(); }}\n");
    for (name, caller) in beside {
        assert_eq!(found(name, &format!("{}{gated}{caller}", helpers())), [7], "{name}");
    }
}

#[test]
fn an_outer_read_keeps_nothing_apart() {
    let run = |name: &str, how: &str, call: &str| {
        format!("pub fn {name}(&self) {{\nlet names = self.names.{how}().unwrap();\nself.{call}();\n}}\n")
    };
    for (name, first, second) in [("write-read", "write", "read"), ("read-write", "read", "write")] {
        let callers = run("x", first, "one") + &run("y", second, "one") + &run("z", "read", "two");
        assert_eq!(found(name, &format!("{}{callers}", helpers())), [7], "{name}");
    }
}

#[test]
fn only_the_first_run_is_known_to_be_alone() {
    let pair = |name: &str| helpers().replace("fn one", &format!("fn {name}"));
    assert_eq!(found("init", &pair("init_pool")), NONE);
    assert_eq!(found("initiate", &pair("initiate_transfer")), [7]);
    let sink = format!("}}\nimpl BaseSinkImpl for Pool {{\nfn start(&self) {{\n{JOBS}\n{WORKERS}\n}}\n");
    assert_eq!(
        found("sink", &format!("pub fn two(&self) {{\n{WORKERS}\n{JOBS}\n}}\n{sink}")),
        NONE
    );
}

#[test]
fn methods_built_for_different_targets_are_not_compared() {
    let pair = |one: &str, two: &str| {
        helpers()
            .replace("fn one", &format!("{one} fn one"))
            .replace("fn two", &format!("{two} fn two"))
    };
    assert_eq!(found("targets", &pair("#[cfg(unix)]", "#[cfg(windows)]")), NONE);
    assert_eq!(found("one-target", &pair("#[cfg(unix)]", "#[cfg(unix)]")), [7]);
    let shared = helpers().replace("fn one(&self)", "fn one(mut self: Arc<Self>)");
    assert_eq!(found("mutable-arc", &shared), [7]);
}

#[test]
fn the_message_names_the_other_method_and_the_way_there() {
    let text = |name: &str, methods: &str| {
        let source = format!("{HEAD}{methods}\n}}\n");
        let sources = [("src/lib.rs", source.as_str())];
        let name = format!("order-message-{name}");
        messages(&OppositeLockOrder::default(), &name, "", &sources).join("\n")
    };
    let through = format!("fn one(&self) {{\n{JOBS}\nself.total();\n}}\nfn other(&self) {{\n{WORKERS}\n{JOBS}\n}}\n");
    assert!(
        text("through", &through).contains("`one` (line 13) locks them the other way round: two threads that run both")
    );
    let reached = format!("{through}fn third(&self) {{\n{WORKERS}\n{JOBS}\n}}");
    assert!(
        text("reached", &reached)
            .contains("`total` reaches `count`, which locks `self.workers` while `self.jobs` is held")
    );
    let itself = format!("fn one(&self) {{\n{{\n{JOBS}\n{WORKERS}\n}}\n{WORKERS}\n{JOBS}\n}}");
    assert!(
        text("itself", &itself)
            .contains("and the same method (line 14) locks them the other way round: two threads that run it")
    );
}

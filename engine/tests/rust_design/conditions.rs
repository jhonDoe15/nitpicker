const CACHE: &str = "
use std::sync::Arc;
pub mod a;
pub mod b;
#[derive(PartialEq)]
pub enum Kind { Memory, Disk }
pub struct Limits { pub soft: bool, pub hard: bool, pub names: Vec<String> }
pub struct Cache { pub limits: Limits, pub kind: Kind, pub size: u32, pub next: Option<Box<Cache>> }
impl Cache {
    pub fn enabled(&self) -> bool { true }
    pub fn bypassing(&self) -> bool { true }
    pub fn advance(&mut self) -> bool { true }
    pub fn limits(&self) -> &Limits { &self.limits }
    pub fn open() -> Result<Self, String> { Err(String::new()) }
}
pub struct Session { pub cache: Arc<Cache> }
pub fn current() -> Option<Cache> { None }
";
const SAME: &str = "cache.enabled() || cache.bypassing()";

fn found(name: &str, files: &[(&str, &str)]) -> Vec<(String, u64, String)> {
    let report = super::report(name, files);
    let rows = report["repeats"].as_array().expect("repeats").iter();
    rows.map(|row| {
        assert_eq!(row["rule"], "repeated-condition");
        let text = |key: &str| row[key].as_str().expect("text").to_string();
        (text("file"), row["line"].as_u64().expect("line"), text("message"))
    })
    .collect()
}

fn user(statements: &str) -> String {
    let parameters = "cache: &Cache, other: &Cache, session: Session";
    format!("use crate::*;\npub fn check({parameters}) -> bool {{\n{statements}\n}}\n")
}

fn pair(name: &str, first: &str, second: &str) -> usize {
    let (a, b) = (user(first), user(second));
    found(name, &[("src/lib.rs", CACHE), ("src/a.rs", &a), ("src/b.rs", &b)]).len()
}

fn each(name: &str, first: &str, seconds: &[&str], expected: usize) {
    for (at, second) in seconds.iter().enumerate() {
        assert_eq!(pair(&format!("{name}-{at}"), first, second), expected, "{second}");
    }
}

#[test]
fn a_renamed_reordered_or_negated_copy_is_reported() {
    let copies = [
        "other.bypassing() || other.enabled()",
        "!cache.enabled() && !cache.bypassing()",
        "!(cache.enabled() || cache.bypassing())",
        "session.cache.enabled() || session.cache.bypassing()",
        "let held = &session.cache; held.enabled() || held.bypassing()",
        "let Some(held) = current() else { return false }; held.enabled() || held.bypassing()",
        "if let Some(held) = current() { held.enabled() || held.bypassing() } else { false }",
        "let held = Cache::open()?; let Cache { size, .. } = other; held.enabled() || held.bypassing()",
        "match Cache::open() { Ok(held) => held.enabled() || held.bypassing(), Err(_) => false }",
        "let held = Cache::open().unwrap(); held.enabled() || held.bypassing()",
        "[1].iter().any(|_| cache.enabled() || cache.bypassing())",
        "if let Some(held) = &cache.next { return held.enabled() || held.bypassing(); } false",
    ];
    each("copy", SAME, &copies, 2);
    let holder = "
use crate::*;
struct Shown<'a, T> { cache: &'a Cache, by: T }
impl<'a, T: Clone> Shown<'a, T> {
    fn shows(&self) -> bool { self.cache.enabled() || self.cache.bypassing() }
}
";
    let files = [("src/lib.rs", CACHE), ("src/a.rs", &user(SAME)), ("src/b.rs", holder)];
    assert_eq!(found("generic-holder", &files).len(), 2);
}

#[test]
fn fields_of_fields_and_comparisons_with_a_constant_are_read() {
    let limits = "cache.limits.soft && !cache.limits.names.is_empty()";
    each(
        "deep",
        limits,
        &["let l = other.limits(); !l.names.is_empty() && l.soft"],
        2,
    );
    let kind = "cache.kind == Kind::Disk && cache.size != 0";
    each(
        "constant",
        kind,
        &["other.size != 0 && crate::Kind::Disk == other.kind"],
        2,
    );
    let others = [
        "cache.kind == Kind::Memory && cache.size != 0",
        "cache.kind == Kind::Disk && cache.size != 1",
    ];
    each("other-constant", kind, &others, 0);
}

#[test]
fn another_decision_or_a_value_of_unknown_type_is_left_alone() {
    let others = [
        "cache.enabled() && cache.bypassing()",
        "cache.enabled() || !cache.bypassing()",
        "cache.enabled() || other.bypassing()",
        "cache.enabled() || cache.bypassing() || true",
        "if cache.enabled() || cache.bypassing() && let Some(_) = current() { true } else { false }",
        "let cache = pick(); cache.enabled() || cache.bypassing()",
        "[pick()].iter().any(|cache| cache.enabled() || cache.bypassing())",
        "for cache in pick() { return cache.enabled() || cache.bypassing(); } false",
    ];
    each("other", SAME, &others, 0);
    let changing = "cache.advance() || cache.enabled()";
    each("changing", changing, &[changing], 0);
    let one = "cache.size == 1 || cache.size == 2";
    each("one-member", one, &[one], 0);
    let chain = "cache.enabled() && cache.bypassing() && let Some(_) = current()";
    let chain = format!("if {chain} {{ true }} else {{ false }}");
    each("chain", &chain, &[&chain], 0);
}

#[test]
fn tests_examples_and_generated_files_are_left_alone() {
    let copy = user(SAME);
    let quiet = [
        ("examples/show.rs", copy.clone()),
        ("tests/all.rs", copy.clone()),
        ("src/b.rs", format!("// @generated\n{copy}")),
        ("src/b.rs", format!("#[cfg(test)]\nmod tests {{\n{copy}}}\n")),
        (
            "src/b.rs",
            format!("#[cfg(test)]\n{}", copy.replace("use crate::*;\n", "")),
        ),
    ];
    for (at, (file, text)) in quiet.iter().enumerate() {
        let files = [
            ("src/lib.rs", CACHE),
            ("src/a.rs", copy.as_str()),
            (*file, text.as_str()),
        ];
        assert_eq!(found(&format!("quiet-{at}"), &files), [], "{file} {at}");
    }
    let twice = format!("{CACHE}#[cfg(unix)]\npub struct Cache;\n");
    let files = [
        ("src/lib.rs", twice.as_str()),
        ("src/a.rs", copy.as_str()),
        ("src/b.rs", copy.as_str()),
    ];
    assert_eq!(found("declared-twice", &files), []);
}

fn advised(name: &str, home: &str, body: &str) -> Vec<(String, u64, String)> {
    let lib = CACHE.replace("    pub fn advance", &format!("    {home}\n    pub fn advance"));
    found(name, &[("src/lib.rs", &lib), ("src/a.rs", &user(body))])
}

#[test]
fn a_method_that_answers_it_is_named_and_not_reported() {
    let named = |name: &str, home: &str| {
        let rows = advised(name, home, SAME);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((rows[0].0.as_str(), rows[0].1), ("src/a.rs", 3));
        rows[0].2.clone()
    };
    let same = named(
        "home",
        "pub(crate) fn live(&self) -> bool { self.enabled() || self.bypassing() }",
    );
    assert!(
        same.contains("`Cache::live()` in src/lib.rs already decides it; call that"),
        "{same}"
    );
    let opposite = named(
        "opposite",
        "pub fn off(&self) -> bool { !(self.enabled() || self.bypassing()) }",
    );
    assert!(
        opposite.contains("`Cache::off()` in src/lib.rs decides the opposite; call it with `!`"),
        "{opposite}"
    );
    let nearby = named(
        "nearby",
        "fn live(&self) -> bool { return self.enabled() || self.bypassing(); }",
    );
    assert!(nearby.contains("already decides it; call that"), "{nearby}");
    let partly = "pub fn act(&self, on: bool) -> bool { self.enabled() || self.bypassing() }";
    assert_eq!(advised("partly", partly, SAME).len(), 2);
}

#[test]
fn a_method_the_caller_cannot_use_is_not_offered_for_a_call() {
    let body = "-> bool { self.enabled() || self.bypassing() }";
    let homes = [
        "pub fn live(self)",
        "pub fn live(&mut self)",
        "pub fn live(self: Arc<Self>)",
        "pub async fn live(&self)",
        "pub unsafe fn live(&self)",
        "pub fn live<T: Default>(&self)",
        "#[cfg(windows)] pub fn live(&self)",
    ];
    for (at, home) in homes.iter().enumerate() {
        let rows = advised(&format!("unusable-{at}"), &format!("{home} {body}"), SAME);
        assert!(rows[0].2.contains("cannot be called from here"), "{home}: {rows:?}");
    }
}

#[test]
fn a_method_is_offered_only_where_its_visibility_reaches() {
    let copy = user(SAME);
    let written = |reach: &str| {
        let body = "self.enabled() || self.bypassing()";
        format!("use crate::*;\nimpl Cache {{ {reach} fn live(&self) -> bool {{ {body} }} }}\n")
    };
    let cases = [
        ("pub(super)", "src/b.rs", false),
        ("pub(super)", "src/a/two.rs", true),
        ("", "src/a/two.rs", false),
    ];
    for (at, (reach, caller, usable)) in cases.into_iter().enumerate() {
        let home = written(reach);
        let folder = "pub mod one;\npub mod two;\n";
        let mut files = vec![
            ("src/lib.rs", CACHE),
            ("src/a/mod.rs", folder),
            ("src/a/one.rs", home.as_str()),
        ];
        files.push((caller, copy.as_str()));
        let rows = found(&format!("reach-{at}"), &files);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].2.contains("call that"), usable, "{reach} {caller}: {rows:?}");
    }
}

#[test]
fn names_that_a_function_declares_are_not_those_of_the_module() {
    let constants = "pub const LIMIT: u32 = 1;\npub const N: u32 = 1;\n";
    let lib = format!("{CACHE}{constants}pub fn held() -> Cache {{ todo!() }}\n");
    let counted = user("cache.enabled() && cache.size == N");
    let limited = "cache.enabled() && cache.size == LIMIT";
    let pairs = [
        (user(limited), user(limited), 2),
        (user(limited), user(&format!("const LIMIT: u32 = 2; {limited}")), 0),
        (counted.clone(), counted.clone(), 2),
        (counted.clone(), counted.replace("check(", "check<const N: u32>("), 0),
        (
            user("let c = held(); c.enabled() || c.bypassing()"),
            user("let c = held(); c.enabled() || c.bypassing()"),
            2,
        ),
        (
            user("let c = held(); c.enabled() || c.bypassing()"),
            user("struct Other; fn held() -> Other { Other } let c = held(); c.enabled() || c.bypassing()"),
            0,
        ),
        (
            user(SAME),
            user(&format!("struct Cache; let cache: Cache = Cache; {SAME}")),
            0,
        ),
    ];
    for (at, (first, second, expected)) in pairs.into_iter().enumerate() {
        let files = [
            ("src/lib.rs", lib.as_str()),
            ("src/a.rs", &first),
            ("src/b.rs", &second),
        ];
        assert_eq!(found(&format!("local-{at}"), &files).len(), expected, "{second}");
    }
}

#[test]
fn a_constant_or_a_method_with_two_declarations_decides_nothing() {
    let limited = "cache.enabled() && cache.size == LIMIT";
    let program = |limit: u32| {
        let asked = user(limited).replace("crate::*", "shop::*");
        format!("const LIMIT: u32 = {limit};\n{asked}fn main() {{}}\n")
    };
    let (one, two) = (program(1), program(2));
    let files = [
        ("src/lib.rs", CACHE),
        ("src/bin/one.rs", one.as_str()),
        ("src/bin/two.rs", two.as_str()),
    ];
    assert_eq!(found("two-programs", &files), []);
    let methods = "pub fn on(&self) -> bool { true } pub fn off(&self) -> bool { true }";
    let lib = format!("{CACHE}pub struct W<T>(T);\nimpl W<u8> {{ {methods} }}\nimpl W<u16> {{ {methods} }}\n");
    let asked = |kind: &str| format!("use crate::*;\npub fn check(w: &W<{kind}>) -> bool {{ w.on() || w.off() }}\n");
    let (one, two) = (asked("u8"), asked("u16"));
    let files = [
        ("src/lib.rs", lib.as_str()),
        ("src/a.rs", one.as_str()),
        ("src/b.rs", two.as_str()),
    ];
    assert_eq!(found("specialised", &files), []);
}

#[test]
fn a_value_read_through_a_trait_or_changed_by_one_is_left_alone() {
    let traits = "
pub struct Guard { pub cache: Cache }
impl Guard { pub fn enabled(&self) -> bool { false } pub fn bypassing(&self) -> bool { false } }
impl std::ops::Deref for Guard { type Target = Cache; fn deref(&self) -> &Cache { &self.cache } }
impl AsRef<Kind> for Cache { fn as_ref(&self) -> &Kind { &self.kind } }
impl AsRef<Limits> for Cache { fn as_ref(&self) -> &Limits { &self.limits } }
pub trait Step { fn step(&mut self) -> bool { true } }
impl Step for Cache {}
pub struct Around<T> { pub it: T, pub on: bool }
";
    let lib = format!("{CACHE}{traits}");
    let bodies = [
        "let c = &*guard; c.enabled() || c.bypassing()",
        "let c: &Kind = cache.as_ref(); let c = cache.as_ref(); c.enabled() || c.bypassing()",
        "cache.step() || cache.enabled()",
        "around.it.step() || around.on",
    ];
    for (at, body) in bodies.iter().enumerate() {
        let text = user(body).replace("cache: &Cache", "guard: Guard, around: Around<Cache>, cache: &Cache");
        let files = [
            ("src/lib.rs", lib.as_str()),
            ("src/a.rs", text.as_str()),
            ("src/b.rs", text.as_str()),
        ];
        assert_eq!(found(&format!("through-{at}"), &files), [], "{body}");
    }
}

#[test]
fn a_comment_stays_out_of_the_message() {
    let (a, b) = (
        user("cache.enabled() // why\n || cache /* é */ .bypassing()"),
        user(SAME),
    );
    let rows = found("comments", &[("src/lib.rs", CACHE), ("src/a.rs", &a), ("src/b.rs", &b)]);
    assert!(
        rows[0].2.starts_with("`cache.enabled() || cache .bypassing()`"),
        "{rows:?}"
    );
}

#[test]
fn a_long_function_is_read_in_a_short_time() {
    let line = |at: usize| {
        format!(
            "let y{at} = y{}; let x = y{at}.enabled() || y{at}.bypassing();\n",
            at - 1
        )
    };
    let aliases: String = (1..3000).map(line).collect();
    let steps = "stats.add(1);\n".repeat(4000);
    let text = user(&format!("let y0 = cache;\n{aliases}{steps}true"));
    let started = std::time::Instant::now();
    found("long", &[("src/lib.rs", CACHE), ("src/a.rs", &text)]);
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
}

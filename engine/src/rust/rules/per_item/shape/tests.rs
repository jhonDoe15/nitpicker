use super::exits::{jump_after, runs_once};
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::regex::RegexPerCall;
use crate::rust::rules::per_item::tests::run;
use crate::rust::rules::support::View;

fn regex(name: &str, library: &str) -> Vec<usize> {
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", library)];
    let found = run(&RegexPerCall::default(), name, "regex = \"1\"\n", &sources);
    found.into_iter().map(|(_, line)| line).collect()
}

#[test]
fn finds_patterns_behind_every_kind_of_loop() {
    let text = "
use regex::Regex;
fn tag(l: &str) -> bool { Regex::new(\"a\").unwrap().is_match(l) }
fn word(l: &str) -> bool { Regex::new(\"b\").unwrap().is_match(l) }
fn part(l: &str) -> bool { Regex::new(\"c\").unwrap().is_match(l) }
fn all(lines: &mut Lines, text: &str) {
    while let Some(l) = lines.next() { tag(l); }
    text.lines().filter(word).count();
    for c in text.lines().chunks(10) { part(c); }
    text.lines().filter(|l| Regex::new(\"d\").unwrap().is_match(l)).count();
}
";
    assert_eq!(regex("loops", text), vec![3, 4, 10]);
}

#[test]
fn leaves_patterns_that_are_compiled_once() {
    let text = "
use regex::Regex;
static C: OnceLock<Regex> = OnceLock::new();
fn tried(l: &str) -> bool { C.get_or_try_init(|| Regex::new(\"a\")); true }
#[cached::proc_macro::once]
fn memo() -> bool { Regex::new(\"a\").is_ok() }
fn table() -> usize { Regex::new(\"a\").unwrap().captures_len() }
fn size() -> usize { static T: LazyLock<usize> = LazyLock::new(|| table()); *T }
fn all(lines: &[String], cache: &mut Map) {
    for l in lines { tried(l); memo(); size(); cache.entry(l).or_insert_with(|| Regex::new(\"a\")); }
    lines.iter().next().map(|x| part(x));
}
fn part(l: &str) -> bool { Regex::new(\"c\").unwrap().is_match(l) }
";
    assert_eq!(regex("kept", text), Vec::<usize>::new());
}

fn source(text: &str) -> SourceFile {
    let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
    SourceFile {
        path: "src/a.rs".into(),
        text: text.to_string(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    }
}

#[test]
fn a_jump_counts_from_the_statement_itself_to_the_end_of_its_block() {
    let file = source("fn f() { loop { one(); break; two(); { three(); } return; four(); } }");
    let view = View::of(&file);
    let after = |text: &str| {
        let statement = view.all().find(|id| view.text(*id) == text).expect("statement");
        jump_after(&view, statement)
    };

    assert_eq!(after("one();"), Some("break_expression"));
    assert_eq!(after("break;"), Some("break_expression"));
    assert_eq!(after("two();"), Some("return_expression"));
    assert_eq!(after("three();"), None);
    assert_eq!(after("four();"), None);
}

#[test]
fn a_call_runs_once_only_when_the_jump_comes_after_it() {
    let file = source("fn f() { loop { early(); { inner(); } if a { return; } } loop { first(); break; last(); } }");
    let view = View::of(&file);
    let once = |text: &str| {
        let call = view.all().find(|id| view.text(*id) == text).expect("call");
        let around = std::iter::successors(Some(call), |at| view.parent(*at))
            .find(|at| view.kind(*at) == "loop_expression")
            .expect("loop");
        runs_once(&view, around, call)
    };

    assert_eq!(
        ["early()", "inner()", "first()", "last()"].map(once),
        [false, false, true, false]
    );
}

#[test]
fn the_jumps_of_a_long_block_are_looked_up_in_proportion_to_its_length() {
    let file = source(&format!("fn f() {{ {} }}", "go(); ".repeat(20_000)));
    let view = View::of(&file);
    let started = std::time::Instant::now();

    let statements = view.all().filter(|id| view.kind(*id) == "expression_statement");
    let left = statements.filter(|id| jump_after(&view, *id).is_some()).count();

    assert_eq!(left, 0);
    let taken = started.elapsed();
    assert!(taken < std::time::Duration::from_secs(5), "took {taken:?}");
}

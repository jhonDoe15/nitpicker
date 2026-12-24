use crate::rust::rules::per_item::regex::RegexPerCall;
use crate::rust::rules::per_item::tests::run;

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

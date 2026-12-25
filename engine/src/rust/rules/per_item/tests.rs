use crate::engine::FileRule;
use crate::engine::finding::Finding;
use crate::engine::source::SourceFile;
use crate::rust::rules::per_item::regex::RegexPerCall;
use std::path::PathBuf;

pub fn run(rule: &dyn FileRule, name: &str, manifest: &str, sources: &[(&str, &str)]) -> Vec<(String, usize)> {
    let file = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or_default().to_string();
    findings(rule, name, manifest, sources).iter().map(|one| (file(&one.file), one.line)).collect()
}

pub fn messages(rule: &dyn FileRule, name: &str, manifest: &str, sources: &[(&str, &str)]) -> Vec<String> {
    findings(rule, name, manifest, sources).into_iter().map(|one| one.message).collect()
}

fn findings(rule: &dyn FileRule, name: &str, manifest: &str, sources: &[(&str, &str)]) -> Vec<Finding> {
    let root: PathBuf = std::env::temp_dir().join(format!("nitpicker-per-item-{}-{name}", std::process::id()));
    std::fs::create_dir_all(root.join("src")).expect("folder");
    let package = format!("[package]\nname = \"demo\"\nedition = \"2021\"\n[dependencies]\n{manifest}");
    std::fs::write(root.join("Cargo.toml"), package).expect("manifest");
    for (path, text) in sources {
        std::fs::create_dir_all(root.join(path).parent().expect("parent")).expect("folder");
        std::fs::write(root.join(path), text).expect("source");
    }
    let mut found: Vec<Finding> = Vec::new();
    for (path, text) in sources {
        let path = root.join(path);
        let tree = crate::engine::runner::parse_text(text, &crate::rust::Rust).expect("tree");
        let shown = path.to_string_lossy().into_owned();
        let (names, lone_returns) = Default::default();
        let file = SourceFile { path: shown, text: text.to_string(), tree, names, lone_returns, above: Default::default(), patterns: Default::default() };
        rule.check(&file, &mut found);
    }
    let project: Box<crate::engine::Project> = Box::new(());
    rule.finish(project.as_ref(), &mut found);
    std::fs::remove_dir_all(&root).ok();
    found.sort();
    found
}

#[test]
fn reports_a_pattern_compiled_by_a_function_called_in_a_loop() {
    let helper = "
use regex::Regex;
pub fn words(line: &str) -> usize { Regex::new(r\"\\w+\").unwrap().find_iter(line).count() }
pub fn inner(line: &str) -> bool { Regex::new(\"a\").unwrap().is_match(line) }
pub fn outer(line: &str) -> bool { inner(line) }
pub fn once(line: &str) -> bool { Regex::new(\"a\").unwrap().is_match(line) }
pub fn kept() -> Regex { Regex::new(\"a\").unwrap() }
pub fn lazy(line: &str) -> bool { static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(\"a\").unwrap()); true }
pub fn built(line: &str, part: &str) -> bool { Regex::new(part).unwrap().is_match(line) }
";
    let caller = "
use crate::b::{words, outer, kept, lazy, built, once};
fn count(lines: &[String]) {
    for line in lines { words(line); outer(line); kept(); lazy(line); built(line, \"a\"); }
    once(\"x\");
}
";
    let rule = RegexPerCall::default();
    let sources = [("src/lib.rs", "mod a;\nmod b;\n"), ("src/a.rs", caller), ("src/b.rs", helper)];
    let found = run(&rule, "regex", "regex = \"1\"\n", &sources);
    assert_eq!(found, vec![("b.rs".to_string(), 3), ("b.rs".to_string(), 4)]);
}

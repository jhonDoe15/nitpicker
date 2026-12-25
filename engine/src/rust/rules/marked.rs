use crate::engine::FileRule;
use crate::rust::rules::per_item::tests::run;

const MARK: &str = "//~";

struct Case {
    name: String,
    sources: Vec<(String, String)>,
}

fn cases(text: &str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("== ") {
            cases.push(Case {
                name: name.to_string(),
                sources: vec![("src/a.rs".to_string(), String::new())],
            });
            continue;
        }
        let case = cases.last_mut().expect("a case starts with `== name`");
        if let Some(path) = line.strip_prefix("@@ ") {
            case.sources.push((path.to_string(), String::new()));
            continue;
        }
        let (_, source) = case.sources.last_mut().expect("source");
        source.push_str(line);
        source.push('\n');
    }
    cases
}

fn marked(case: &Case) -> Vec<(String, usize)> {
    let mut places = Vec::new();
    for (path, source) in &case.sources {
        let file = path.rsplit('/').next().unwrap_or_default();
        let lines = source.lines().enumerate().filter(|(_, line)| line.contains(MARK));
        places.extend(lines.map(|(at, _)| (file.to_string(), at + 1)));
    }
    places.sort();
    places
}

pub fn check(rule: fn() -> Box<dyn FileRule>, dependencies: &str, kind: &str, text: &str) {
    let mut wrong = Vec::new();
    for (at, case) in cases(text).iter().enumerate() {
        let sources: Vec<(&str, &str)> = case
            .sources
            .iter()
            .map(|(path, source)| (path.as_str(), source.as_str()))
            .collect();
        let found = run(rule().as_ref(), &format!("{kind}-{at}"), dependencies, &sources);
        let expected = marked(case);
        if found != expected {
            wrong.push(format!("{}: expected {expected:?}, found {found:?}", case.name));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} cases are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

pub fn check_silent(rule: fn() -> Box<dyn FileRule>, dependencies: &str, kind: &str, text: &str) {
    assert!(
        cases(text).iter().all(|case| marked(case).is_empty()),
        "a silent case has no mark"
    );
    check(rule, dependencies, kind, text);
}

use super::{Request, PER_REQUEST};

#[test]
fn a_request_keeps_its_own_values() {
    let request = Request::default().with("--main-roots", "a").with("--errorprone-only", "A,B").with("--errorprone-only", "C");
    assert_eq!(request.paths("--main-roots"), vec![std::path::PathBuf::from("a")]);
    assert_eq!(request.names("--errorprone-only"), Some(vec!["A".to_string(), "B".to_string(), "C".to_string()]));
    assert_eq!(request.text("--errorprone-only"), Some("C"));
    assert_eq!(Request::default().names("--errorprone-only"), None);
}

#[test]
#[should_panic(expected = "no setting of a request")]
fn a_build_wide_setting_is_not_a_request_value() {
    let _ = Request::default().with("--jdk", "/jdk");
}

#[test]
fn every_flag_of_a_request_is_a_setting() {
    for flag in PER_REQUEST {
        assert!(crate::engine::settings::SETTINGS.iter().any(|setting| setting.flag == *flag), "{flag}");
    }
}

fn sources(folder: &std::path::Path, found: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).expect("folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push((path.display().to_string(), std::fs::read_to_string(&path).expect("source")));
        }
    }
}

/// The flags read from the process-wide settings: the same for every source set of a build.
const BUILD_WIDE: &[&str] = &[
    "--deeply-nested-max-depth",
    "--format",
    "--jdk",
    "--slow-files",
    "--spotbugs-exact",
    "--spotbugs-low-priority",
    "--synthetic-parameter-names",
];

#[test]
fn only_build_wide_flags_are_read_from_the_process_wide_settings() {
    let mut found = Vec::new();
    sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    let call = regex::Regex::new(r#"settings::(text|on|names|paths)\(\s*([^)]*)"#).expect("regex");
    for (path, text) in found.iter().filter(|(path, _)| !path.ends_with("request/tests.rs")) {
        for read in call.captures_iter(text) {
            let argument = read[2].trim();
            let flag = argument.strip_prefix('"').and_then(|rest| rest.strip_suffix('"'));
            assert!(flag.is_some_and(|flag| BUILD_WIDE.contains(&flag)), "{path} reads {argument} from the process-wide settings");
        }
    }
    assert!(BUILD_WIDE.iter().all(|flag| !PER_REQUEST.contains(flag)));
}

fn findings(folder: &std::path::Path, request: Request) -> Vec<String> {
    let files = vec![folder.join("main/Pool.java")];
    let only = ["ThreadLocalNeverRemoved".to_string(), "_ErrorProne".to_string()];
    let options = crate::engine::Options { request, ..crate::engine::Options::default() };
    let result = crate::engine::runner::run(&files, &crate::java::Java, Some(&only), 0, &options);
    let mut found: Vec<String> = result.findings.iter().map(|found| format!("{}:{}", found.rule, found.line)).collect();
    found.sort();
    found
}

#[test]
fn two_requests_in_one_process_keep_their_own_settings() {
    let folder = std::env::temp_dir().join(format!("np-request-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("main")).expect("folder");
    let source = "package p;\nclass Pool {\n  private static final ThreadLocal<String> CURRENT = new ThreadLocal<>();\n  void start(String value) {\n    CURRENT.set(value);\n    int x = 1;\n    x = x;\n    new IllegalStateException(\"x\");\n  }\n}\n";
    std::fs::write(folder.join("main/Pool.java"), source).expect("source");
    let main = folder.join("main").display().to_string();
    let first = || Request::default().with("--errorprone-only", "SelfAssignment").with("--main-roots", &main);
    let second = Request::default().with("--errorprone-only", "DeadException").with("--main-roots", &folder.join("test").display().to_string());
    let before = findings(&folder, first());
    let other = findings(&folder, second);
    let after = findings(&folder, first());
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(before, vec!["SelfAssignment:7".to_string(), "ThreadLocalNeverRemoved:3".to_string()]);
    assert_eq!(other, vec!["DeadException:8".to_string()]);
    assert_eq!(after, before);
}

fn xpath_findings(folder: &std::path::Path, request: Request) -> Vec<String> {
    let files = vec![folder.join("Quiet.java")];
    let only = ["_XPath".to_string()];
    let options = crate::engine::Options { request, ..crate::engine::Options::default() };
    let result = crate::engine::runner::run(&files, &crate::java::Java, Some(&only), 0, &options);
    let mut found: Vec<String> = result.findings.iter().map(|found| format!("{}:{}", found.rule, found.line)).collect();
    found.sort();
    found
}

#[test]
fn two_requests_in_one_process_keep_their_own_xpath_rules_and_suppress_marker() {
    let folder = std::env::temp_dir().join(format!("np-request-xpath-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let source = "package p;\nclass Quiet {\n  void a() {} // KEEPQUIET\n  void b() {} // NOPMD\n}\n";
    std::fs::write(folder.join("Quiet.java"), source).expect("source");
    for name in ["First", "Second"] {
        let rules = serde_json::json!([{ "name": name, "xpath": "//MethodDeclaration", "message": "a method" }]);
        std::fs::write(folder.join(format!("{name}.json")), rules.to_string()).expect("rules");
    }
    let rules_of = |name: &str| folder.join(format!("{name}.json")).display().to_string();
    let first = || Request::default().with("--xpath-rules", &rules_of("First")).with("--suppress-marker", "KEEPQUIET");
    let second = Request::default().with("--xpath-rules", &rules_of("Second"));
    let before = xpath_findings(&folder, first());
    let other = xpath_findings(&folder, second);
    let after = xpath_findings(&folder, first());
    std::fs::remove_dir_all(&folder).ok();
    assert_eq!(before, vec!["First:4".to_string()]);
    assert_eq!(other, vec!["Second:3".to_string()]);
    assert_eq!(after, before);
}

#[test]
fn a_thread_cache_starts_empty_for_another_request() {
    let slot = std::cell::RefCell::new(super::cache::Kept::<Vec<u32>>::new());
    let (first, second) = (super::cache::next_number(), super::cache::next_number());
    super::cache::for_request(&slot, first).push(1);
    assert_eq!(*super::cache::for_request(&slot, first), vec![1]);
    assert!(super::cache::for_request(&slot, second).is_empty());
}

#[test]
fn a_thread_cache_keeps_requests_that_interleave() {
    let slot = std::cell::RefCell::new(super::cache::Kept::<Vec<u32>>::new());
    let numbers: Vec<u64> = (0..=super::cache::KEPT).map(|_| super::cache::next_number()).collect();
    super::cache::for_request(&slot, numbers[0]).push(1);
    super::cache::for_request(&slot, numbers[1]).push(2);
    assert_eq!(*super::cache::for_request(&slot, numbers[0]), vec![1]);
    assert_eq!(*super::cache::for_request(&slot, numbers[1]), vec![2]);
    for number in &numbers[2..] {
        super::cache::for_request(&slot, *number).push(3);
    }
    assert!(super::cache::for_request(&slot, numbers[0]).is_empty(), "the one used longest ago goes first");
}

use super::*;
use crate::typescript::typed::serve::serve;

fn args(text: &[&str]) -> Vec<String> {
    text.iter().map(|arg| arg.to_string()).collect()
}

#[test]
fn refuses_calls_it_cannot_serve() {
    let missing = answer(&args(&["--compiler", "tsc"]), &mut None);
    assert_eq!(missing.status, serve::BAD_REQUEST);
    let stray = answer(&args(&["--fast", "yes"]), &mut None);
    assert_eq!((stray.status, stray.stderr.as_str()), (serve::BAD_REQUEST, "unknown argument --fast"));
    let unpaired = answer(&args(&["--compiler"]), &mut None);
    assert_eq!(unpaired.stderr, "--compiler needs a value");
}

#[test]
fn a_missing_compiler_means_types_unavailable() {
    let answered = answer(&args(&["--compiler", "/nonexistent/tsc", "--project", "p.json", "--scoped", "s.json"]), &mut None);
    assert_eq!(answered.status, serve::TYPES_UNAVAILABLE);
    assert!(answered.findings.is_none());
}

#[test]
fn the_server_reads_type_check_jobs() {
    let input = r#"{"command": "typescript-typecheck", "args": ["--compiler", "/nonexistent/tsc", "--project", "p.json"]}"#;
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output).unwrap();
    let answer: Answer = serde_json::from_str(String::from_utf8(output).unwrap().trim()).unwrap();
    assert_eq!(answer.status, serve::TYPES_UNAVAILABLE);
}

#[test]
fn only_a_list_or_null_answer_lists_diagnostics() {
    assert_eq!(listed("m", json!([{ "code": 1 }])), Ok(vec![json!({ "code": 1 })]));
    assert_eq!(listed("m", Value::Null), Ok(Vec::new()));
    assert_eq!(listed("m", json!({ "error": "x" })), Err(r#"m answered {"error":"x"}, not a list"#.to_string()));
}

#[test]
fn names_the_tsconfig_as_the_compiler_does() {
    let named = compiler_path("p/tsconfig.json");
    assert!(named.ends_with("/p/tsconfig.json") && !named.contains('\\'));
    assert!(std::path::Path::new(&named).is_absolute());
}

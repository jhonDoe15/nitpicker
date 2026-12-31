use super::*;
use crate::typescript::typed::serve::serve;

fn args(text: &[&str]) -> Vec<String> {
    text.iter().map(ToString::to_string).collect()
}

#[test]
fn a_finding_comes_back_with_every_field() {
    let edit = |text: &str| Resolved {
        start: 1,
        end: 2,
        text: text.to_string(),
    };
    let finding = Finding {
        file: "src/a.ts".into(),
        line: 3,
        column: 4,
        rule: "no-parameter-mutation".into(),
        message: "a \u{e000} b".into(),
        symbol: Some("s".into()),
        priority: Some(2),
        arguments: Some(vec!["x".into()]),
        end: Some((5, 6)),
    };
    let reported = Reported {
        finding,
        end: Some((7, 8)),
        conditions: vec![("kind".into(), "value".into())],
        offered: Offered {
            fix: Some(edit("f")),
            suggest: vec![("id".into(), "{}".into(), edit("s"))],
        },
        silenced_over: Some([(3, 4), (7, 9)]),
        halves: Some(Halves::of("")),
    };
    let text = serde_json::to_string(&sent(reported.clone())).unwrap();
    assert_eq!(received(serde_json::from_str(&text).unwrap()), reported);
}

#[test]
fn refuses_calls_it_cannot_serve() {
    let files = (Vec::new(), Vec::new());
    let missing = answer(
        &args(&["--compiler", "tsc", "--project", "p.json"]),
        files.clone(),
        &mut None,
    );
    assert_eq!(missing.status, serve::BAD_REQUEST);
    let unknown = answer(
        &args(&["--compiler", "tsc", "--project", "p.json", "--rules", "no-such-rule"]),
        files.clone(),
        &mut None,
    );
    assert_eq!(
        (unknown.status, unknown.stderr.as_str()),
        (serve::BAD_REQUEST, "unknown rule no-such-rule")
    );
    let stray = answer(&args(&["--fast", "yes"]), files, &mut None);
    assert_eq!(stray.stderr, "unknown argument --fast");
}

#[test]
fn a_missing_compiler_means_types_unavailable() {
    let call = args(&[
        "--compiler",
        "/nonexistent/tsc",
        "--project",
        "p.json",
        "--rules",
        "no-parameter-mutation",
    ]);
    let answered = answer(
        &call,
        (vec![("a.ts".into(), "a.ts".into(), 0)], vec![Vec::new()]),
        &mut None,
    );
    assert_eq!(answered.status, serve::TYPES_UNAVAILABLE);
    assert!(answered.findings.is_none());
}

#[test]
fn the_server_reads_lint_jobs_and_refuses_unknown_commands() {
    let input = [
        r#"{"id": 1, "command": "typescript-lint", "args": ["--compiler", "/nonexistent/tsc", "--project", "p.json", "--rules", "no-parameter-mutation"], "files": []}"#,
        r#"{"id": 2, "command": "java", "args": []}"#,
    ]
    .join("\n");
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output).unwrap();
    let mut answers: Vec<Answer> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    answers.sort_by_key(|answer| answer.id);
    assert_eq!(
        answers.iter().map(|answer| answer.id).collect::<Vec<_>>(),
        [Some(1), Some(2)]
    );
    assert_eq!(
        answers.iter().map(|answer| answer.status).collect::<Vec<_>>(),
        [serve::TYPES_UNAVAILABLE, serve::BAD_REQUEST]
    );
    assert_eq!(answers[1].stderr, "unknown command java");
}

#[test]
fn no_server_listening_leaves_the_rules_to_the_call() {
    let address = std::env::temp_dir().join(format!("nitpicker-no-typed-server-{}", std::process::id()));
    let file = Listed {
        path: "a.ts".into(),
        display: "a.ts".into(),
        settings: Vec::new(),
    };
    let forwarded = forward(
        &address.to_string_lossy(),
        (Path::new("tsc"), "p.json"),
        &["no-parameter-mutation"],
        &[&file],
    );
    assert!(forwarded.is_none());
}

#[test]
fn sends_each_distinct_settings_list_once() {
    let listed = |path: &str, settings: &[&str]| Listed {
        path: path.into(),
        display: path.into(),
        settings: settings.iter().map(|setting| (*setting).into()).collect(),
    };
    let files = [
        listed("a.ts", &["r.k=1"]),
        listed("b.ts", &["r.k=2"]),
        listed("c.ts", &["r.k=1"]),
    ];
    let (served, lists) = shared_settings(&files.iter().collect::<Vec<_>>());
    assert_eq!(lists, vec![vec!["r.k=1".to_string()], vec!["r.k=2".to_string()]]);
    assert_eq!(served.iter().map(|file| file.2).collect::<Vec<_>>(), [0, 1, 0]);
    let again = with_settings(served, &lists).unwrap();
    assert_eq!(
        again.iter().map(|file| file.settings.clone()).collect::<Vec<_>>(),
        files.iter().map(|file| file.settings.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn refuses_a_file_that_names_no_settings_list() {
    let call = args(&[
        "--compiler",
        "/nonexistent/tsc",
        "--project",
        "p.json",
        "--rules",
        "no-parameter-mutation",
    ]);
    let answered = answer(
        &call,
        (vec![("a.ts".into(), "a.ts".into(), 1)], vec![Vec::new()]),
        &mut None,
    );
    assert_eq!(
        (answered.status, answered.stderr.as_str()),
        (serve::BAD_REQUEST, "no settings list 1")
    );
}

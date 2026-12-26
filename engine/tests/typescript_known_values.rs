//! Rules of the untyped pass that ask for a type: one case or two per rule that they answered the wrong way before
//! they asked, against a real TypeScript 7 compiler when one is installed. The expected rows are what the
//! ESLint-plugin rules give (`node engine/parity/typescript-typed-rule-expected.mts <tsconfig> <list> <out> <rule>`,
//! the rows of all rules in one file; the logger rule's row is the one its own test expects, since its libraries come
//! from the project's policy).
mod lint_rows;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[path = "support/compiler.rs"]
mod compiler;

type Row = Vec<serde_json::Value>;

const LOGGERS: &str = "\tno-dropped-log-arguments.loggers=[\"pino\"]";
const RULES: [&str; 26] = [
    "no-btoa-on-runtime-text",
    "no-collected-stream-rows",
    "no-dropped-log-arguments",
    "no-falsy-error-check",
    "no-hand-quoted-generated-code",
    "no-in-memory-query",
    "no-non-latin1-header-value",
    "no-raw-http-value",
    "no-sql-string-building",
    "no-string-length-as-byte-count",
    "no-surrogate-splitting-cut",
    "no-unbounded-query-array",
    "no-uncoerced-request-input",
    "no-unescaped-css-selector",
    "no-unescaped-html-interpolation",
    "no-unescaped-pattern-translation",
    "no-unordered-query",
    "no-untrimmed-request-text",
    "no-wasted-collection-step",
    "promise-wait-deadline",
    "require-abort-signal-forwarding",
    "require-error-listener",
    "require-http-timeout",
    "require-promise-reject",
    "time-unit-mismatch",
    "unbounded-reactive-fan-out",
];

fn listed(sources: &Path) -> Vec<String> {
    let cases = RULES
        .iter()
        .flat_map(|rule| ["missed.ts", "misfired.ts"].map(|name| format!("{rule}/{name}")));
    let found = cases.filter(|case| sources.join(case).is_file());
    found
        .map(|case| format!("{}\tsrc/{case}{LOGGERS}", sources.join(&case).display()))
        .collect()
}

/// The findings without their fixes, which some rules leave to the ESLint plugin.
fn sorted(rows: Vec<Row>) -> Vec<String> {
    let mut texts: Vec<String> = rows
        .iter()
        .map(|row| serde_json::to_string(&row[..7.min(row.len())]).expect("text"))
        .collect();
    texts.sort();
    texts
}

fn lint(name: &str, lines: &[String], project: &Path, compiler: &Path) -> Vec<Row> {
    let list = std::env::temp_dir().join(format!("nitpicker-engine-{name}-{}.tsv", std::process::id()));
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", &RULES.join(","), "--files"])
        .arg(&list)
        .arg("--compiler")
        .arg(compiler)
        .arg("--project")
        .arg(project.join("tsconfig.json"))
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_file(&list);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    lint_rows::rows(&output.stdout)
}

#[test]
fn a_rule_that_asks_for_a_type_answers_with_it() {
    let Some(compiler) = compiler::installed() else {
        eprintln!("no TypeScript 7 compiler installed; rules that ask for a type not compared");
        return;
    };
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let project = tests.join("fixtures/typescript-known-values");
    let lines = listed(&project.join("src"));
    let covered: BTreeSet<&str> = RULES
        .into_iter()
        .filter(|rule| lines.iter().any(|line| line.contains(&format!("\tsrc/{rule}/"))))
        .collect();
    assert_eq!(covered.len(), RULES.len());
    let found = lint("known-values", &lines, &project, &compiler);
    let expected = std::fs::read_to_string(tests.join("expected/typescript-known-values.json")).expect("expected");
    let expected: Vec<Row> = serde_json::from_str(&expected).expect("json");
    assert_eq!(sorted(found), sorted(expected));
}

/// Interfaces that extend two interfaces with one base, thirty levels deep.
fn diamonds() -> String {
    let level = |at: usize| {
        let below = at - 1;
        format!(
            "interface L{at} extends D{below} {{}}\ninterface R{at} extends D{below} {{}}\ninterface D{at} extends L{at}, R{at} {{}}\n"
        )
    };
    let levels: String = (1..=30).map(level).collect();
    let wait = "new Promise((resolve, reject) => { emitter.on('end', resolve); emitter.on('error', reject); })";
    format!(
        "interface D0 {{ on(event: string, listener: (value: unknown) => void): this }}\n{levels}export const ready = (emitter: D30) => {wait};\n"
    )
}

/// A type or a helper that is reached many times is read once; each of these files takes minutes else.
#[test]
fn what_is_reached_many_times_is_read_once() {
    let Some(compiler) = compiler::installed() else {
        eprintln!("no TypeScript 7 compiler installed; repeated questions not checked");
        return;
    };
    let project = std::env::temp_dir().join(format!("nitpicker-engine-repeated-{}", std::process::id()));
    std::fs::create_dir_all(project.join("src")).expect("folder");
    let config = r#"{ "compilerOptions": { "types": [], "lib": ["ES2022"], "strict": true }, "include": ["src"] }"#;
    std::fs::write(project.join("tsconfig.json"), config).expect("config");
    let calls = "  helper(socket);\n".repeat(200);
    let files = [
        ("diamonds.ts", diamonds()),
        (
            "helper.ts",
            format!(
                "declare class Socket {{ on(event: string, listener: () => void): this }}\nfunction helper(socket: Socket) {{\n{calls}}}\nhelper(new Socket());\nexport {{}};\n"
            ),
        ),
    ];
    let lines = files.map(|(name, text)| {
        let file = project.join("src").join(name);
        std::fs::write(&file, text).expect("source");
        format!("{}\t{name}", file.display())
    });
    let started = std::time::Instant::now();
    let found = lint("repeated", &lines, &project, &compiler);
    let _ = std::fs::remove_dir_all(&project);
    assert!(
        found
            .iter()
            .all(|row| row[1].as_str().is_some_and(|rule| !rule.starts_with('!'))),
        "{found:?}"
    );
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}

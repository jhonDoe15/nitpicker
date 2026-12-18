//! `test-rules`: each rule's `examples` are its tests. Every invalid snippet must give a finding of the rule, at each
//! `/*^*/` marker when it has any, and every valid snippet none. The snippets run as files through the same passes
//! as a project's files, with the rule's `files` globs left out. A plugin rule's examples run through its plugin, and
//! a plugin that stops on an example fails that example with the plugin's message.
use super::language::Language;
use super::rule::Rule;
use crate::engine::Language as _;
use std::path::{Path, PathBuf};

pub const MARKER: &str = "/*^*/";

/// One snippet of one rule, written to a file.
struct Example {
    rule: usize,
    valid: bool,
    index: usize,
    path: PathBuf,
    text: String,
}

/// A finding as the passes give it: file, rule, line, column (UTF-16 units, from 1) and message.
type Row = (String, String, usize, usize, String);

/// Java wrappings tried in order until the snippet parses: as a file, as class members, as a method body.
const JAVA: &[(&str, &str)] = &[("", ""), ("class Example {\n", "\n}\n"), ("class Example {\nvoid example() throws Exception {\n", "\n}\n}\n")];

/// What a Java file holds at its top, and what its first class holds; the grammar also takes statements in both
/// places, which javac does not.
const DECLARATIONS: &[&str] = &[
    "package_declaration", "import_declaration", "class_declaration", "interface_declaration", "enum_declaration",
    "record_declaration", "annotation_type_declaration", "module_declaration", "line_comment", "block_comment",
];

/// What a class body holds; the grammar also takes statements there.
const MEMBERS: &[&str] = &[
    "field_declaration", "method_declaration", "constructor_declaration", "block",
    "static_initializer", "class_declaration", "interface_declaration", "enum_declaration", "record_declaration",
    "annotation_type_declaration", "line_comment", "block_comment", ";",
];

/// The snippet as a Java file. One run reads every example as one project, so an example without a package gets a
/// package of its own: two examples that both declare `Orders` must not see each other's members.
fn java_text(snippet: &str, number: usize) -> String {
    let mut parser = tree_sitter::Parser::new();
    let java = crate::java::Java;
    parser.set_language(&java.grammar()).expect("grammar");
    let mut kinds = |text: &str| {
        let masked = java.grammar_text(text).unwrap_or_else(|| text.to_string());
        let tree = parser.parse(&masked, None).filter(|tree| !tree.root_node().has_error())?;
        let root = tree.root_node();
        let mut cursor = root.walk();
        let mut top: Vec<String> = root.named_children(&mut cursor).map(|child| child.kind().to_string()).collect();
        let mut classes = root.walk();
        let class = root.named_children(&mut classes).find(|child| child.kind() == "class_declaration");
        let body = class.and_then(|class| class.child_by_field_name("body"));
        if let Some(body) = body {
            let mut cursor = body.walk();
            let statement = |member: &tree_sitter::Node| {
                let returns = member.child_by_field_name("type").and_then(|kind| kind.utf8_text(masked.as_bytes()).ok());
                member.kind() == "method_declaration" && returns == Some("new")
            };
            top.extend(
                body.named_children(&mut cursor)
                    .map(|member| if statement(&member) { "statement".to_string() } else { member.kind().to_string() })
                    .filter(|kind| !MEMBERS.contains(&kind.as_str())),
            );
        }
        Some(top)
    };
    for (before, after) in JAVA {
        let text = format!("{before}{snippet}{after}");
        let Some(top) = kinds(&text) else { continue };
        if !top.iter().all(|kind| DECLARATIONS.contains(&kind.as_str())) {
            continue;
        }
        if top.iter().any(|kind| kind == "package_declaration") {
            return text;
        }
        return format!("package examples.e{number}; {text}");
    }
    format!("package examples.e{number}; {snippet}")
}

fn extension(language: Language, snippet: &str) -> &'static str {
    let parses_as_ts = || {
        let allocator = oxc_allocator::Allocator::default();
        oxc_parser::Parser::new(&allocator, snippet, oxc_span::SourceType::ts()).parse().diagnostics.is_empty()
    };
    match language {
        Language::TypeScript if parses_as_ts() => "ts",
        Language::TypeScript => "tsx",
        Language::JavaScript => "js",
        Language::Java => "java",
        Language::Rust => "rs",
        Language::Python => "py",
    }
}

fn strip_python_marker_rest<'a>(stripped_before: &str, rest_after_marker: &'a str) -> &'a str {
    let line_prefix = stripped_before.rsplit('\n').next().unwrap_or_default();
    if line_prefix.bytes().all(|b| matches!(b, b' ' | b'\t')) {
        if let Some(after_space) = rest_after_marker.strip_prefix(' ') {
            return after_space;
        }
    }
    rest_after_marker
}

fn strip_python_markers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(MARKER) {
        out.push_str(&rest[..at]);
        rest = strip_python_marker_rest(&out, &rest[at + MARKER.len()..]);
    }
    out.push_str(rest);
    out
}

/// Line and column (UTF-16 units, from 1) of the first code after each marker.
/// When `strip` is true (Python, where `/*^*/` is not a comment), positions are computed in the text
/// with markers removed, matching the file parsed by the Python runner.
fn markers(text: &str, strip: bool) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut stripped = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(MARKER) {
        stripped.push_str(&rest[..at]);
        rest = &rest[at + MARKER.len()..];
        if strip {
            rest = strip_python_marker_rest(&stripped, rest);
        }
        let leading_ws = rest.len() - rest.trim_start().len();
        let before = if strip {
            let mut prefix = stripped.clone();
            prefix.push_str(&rest[..leading_ws]);
            prefix
        } else {
            let mut prefix = stripped.clone();
            prefix.push_str(MARKER);
            prefix.push_str(&rest[..leading_ws]);
            prefix
        };
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or_default().encode_utf16().count() + 1;
        found.push((line, column));
        if !strip {
            stripped.push_str(MARKER);
        }
    }
    found
}

/// The compiler's project for the typed examples: every TypeScript example, each a module of its own.
const EXAMPLES_PROJECT: &str = r#"{"compilerOptions":{"strict":true,"target":"es2022","module":"esnext","moduleDetection":"force","lib":["es2022","dom"],"noEmit":true,"skipLibCheck":true},"include":["**/*.ts","**/*.tsx"]}"#;

fn rows_of_typescript(examples: &[&Example], rules: Vec<Rule>, compiler: Option<&Path>, scratch: &Path) -> Result<Vec<Row>, Vec<String>> {
    if examples.is_empty() {
        return Ok(Vec::new());
    }
    let typed = rules.iter().any(Rule::needs_types);
    super::typescript::activate(rules);
    let types = match compiler.filter(|_| typed) {
        Some(compiler) => {
            let project = scratch.join("tsconfig.json");
            std::fs::write(&project, EXAMPLES_PROJECT).map_err(|error| vec![format!("{}: {error}", project.display())])?;
            let opened = crate::typescript::rules::typed::types::Types::open(compiler, &project.display().to_string());
            Some(opened.map_err(|reason| vec![format!("the TypeScript 7 compiler did not open the examples: {reason}")])?)
        }
        None => None,
    };
    let listed: Vec<_> = examples
        .iter()
        .map(|example| {
            let path = example.path.display().to_string();
            crate::typescript::rules::Listed { display: path.clone(), path, settings: Vec::new() }
        })
        .collect();
    let selection = crate::typescript::rules::selected(Some(&[]));
    let found = crate::typescript::rules::lint_files(&listed, &selection, types);
    Ok(found.into_iter().map(|reported| (reported.finding.file, reported.finding.rule, reported.finding.line, reported.finding.column, reported.finding.message)).collect())
}

fn rows_of_java(examples: &[&Example], rules: Vec<Rule>) -> Vec<Row> {
    if examples.is_empty() {
        return Vec::new();
    }
    super::java::activate(rules);
    let files: Vec<PathBuf> = examples.iter().map(|example| example.path.clone()).collect();
    let result = crate::engine::runner::run(&files, &crate::java::Java, Some(&[]), 0, &crate::engine::Options::default());
    let broken = result.broken_files.into_iter().map(|file| (file, "!parse".to_string(), 0, 0, "the Java grammar cannot read it".to_string()));
    result.findings.into_iter().map(|found| (found.file, found.rule, found.line, found.column, found.message)).chain(broken).collect()
}

fn rows_of_rust(examples: &[&Example], rules: Vec<Rule>) -> Vec<Row> {
    if examples.is_empty() {
        return Vec::new();
    }
    super::rust::activate(rules);
    let files: Vec<PathBuf> = examples.iter().map(|example| example.path.clone()).collect();
    let result = crate::engine::runner::run(&files, &crate::rust::Rust, None, 0, &crate::engine::Options::default());
    let broken = result.broken_files.into_iter().map(|file| (file, "!parse".to_string(), 0, 0, "the Rust grammar cannot read it".to_string()));
    result.findings.into_iter().map(|found| (found.file, found.rule, found.line, found.column, found.message)).chain(broken).collect()
}

fn rows_of_python(examples: &[&Example], rules: Vec<Rule>) -> Vec<Row> {
    if examples.is_empty() {
        return Vec::new();
    }
    let compiled: Vec<_> = rules.iter().map(super::python::compile).collect();
    let mut rows = Vec::new();
    for example in examples {
        let path = example.path.display().to_string();
        match crate::python::parse_file(&example.path, ruff_python_ast::PythonVersion::latest()) {
            Err(reason) => rows.push((path, "!parse".to_string(), 0, 0, reason)),
            Ok(parsed) => {
                let mut findings = Vec::new();
                super::python::run_compiled(&parsed, &compiled, &mut findings);
                rows.extend(findings.into_iter().map(|found| (found.file, found.rule, found.line, found.column, found.message)));
            }
        }
    }
    rows
}

/// What is wrong with one example, if anything.
fn verdict(example: &Example, id: &str, language: Language, rows: &[Row]) -> Option<String> {
    let path = example.path.display().to_string();
    let mine: Vec<&Row> = rows.iter().filter(|(file, _, _, _, _)| *file == path).collect();
    let broken: Vec<&&Row> = mine.iter().filter(|(_, rule, _, _, _)| rule.starts_with('!') && (rule == "!parse" || rule[1..] == *id)).collect();
    let unread = mine.iter().find(|(_, rule, _, _, _)| rule == "!types");
    if let Some((_, rule, _, _, message)) = broken.first().map(|row| **row).or(unread.copied()) {
        return Some(format!("{} ({rule}): {message}", if rule == "!parse" { "does not parse" } else { "the rule cannot run on it" }));
    }
    let found: Vec<(usize, usize, &str)> = mine.iter().filter(|(_, rule, _, _, _)| rule == id).map(|(_, _, line, column, message)| (*line, *column, message.as_str())).collect();
    let line_of = |(line, column): (usize, usize)| format!("{line}:{column}");
    if example.valid {
        let (line, column, message) = found.first()?;
        return Some(format!("gives a finding at {}: {message}", line_of((*line, *column))));
    }
    if found.is_empty() {
        return Some("gives no finding".into());
    }
    let missed: Vec<String> = markers(&example.text, language == Language::Python).into_iter().filter(|at| !found.iter().any(|(line, column, _)| (*line, *column) == *at)).map(line_of).collect();
    if missed.is_empty() {
        return None;
    }
    let seen: Vec<String> = found.iter().map(|(line, column, _)| line_of((*line, *column))).collect();
    Some(format!("gives no finding at the marker at {} (found at {})", missed.join(", "), seen.join(", ")))
}

/// What running the examples gave: a line per failing example, how many examples ran, and a warning per rule whose
/// examples prove nothing or did not run.
pub struct Outcome {
    pub failures: Vec<String>,
    pub count: usize,
    pub warnings: Vec<String>,
}

/// Runs the examples of the rules the paths hold. The examples of a rule that asks for types run only with the
/// TypeScript 7 `compiler`.
pub fn run(paths: &[PathBuf], scratch: &Path, compiler: Option<&Path>) -> Result<Outcome, Vec<String>> {
    let load = || {
        let loaded = super::load(paths);
        match loaded.problems.is_empty() {
            true => {
                loaded.rules.iter().filter_map(|(_, rule)| rule.loaded.as_deref()).for_each(super::plugin::Plugin::keep_starting);
                Ok(loaded.rules)
            }
            false => Err(loaded.problems.iter().map(ToString::to_string).collect::<Vec<_>>()),
        }
    };
    let rules = load()?;
    let untested = |rule: &Rule| rule.language == Language::TypeScript && rule.needs_types() && compiler.is_none();
    let mut warnings = Vec::new();
    for (file, rule) in &rules {
        if untested(rule) {
            warnings.push(format!("{file}: {}: the examples ask for types and did not run; give --compiler", rule.id));
        }
    }
    let mut examples = Vec::new();
    for (number, (_, rule)) in rules.iter().enumerate().filter(|(_, (_, rule))| !untested(rule)) {
        let folder = scratch.join(format!("{number}-{}", rule.id));
        std::fs::create_dir_all(&folder).map_err(|error| vec![format!("{}: {error}", folder.display())])?;
        let cases = rule.invalid.iter().map(|text| (false, text)).chain(rule.valid.iter().map(|text| (true, text)));
        let mut counts = [0, 0];
        for (valid, snippet) in cases {
            counts[usize::from(valid)] += 1;
            let index = counts[usize::from(valid)];
            let text = if rule.language == Language::Java { java_text(snippet, examples.len()) } else { format!("{snippet}\n") };
            let written = if rule.language == Language::Python { strip_python_markers(&text) } else { text.clone() };
            let name = format!("{}-{index}.{}", if valid { "valid" } else { "invalid" }, extension(rule.language, snippet));
            let path = folder.join(name);
            std::fs::write(&path, &written).map_err(|error| vec![format!("{}: {error}", path.display())])?;
            examples.push(Example { rule: number, valid, index, path, text });
        }
    }
    let family = |language: Language| match language {
        Language::Java | Language::Rust | Language::Python => language,
        _ => Language::TypeScript,
    };
    let unfiltered = |rules: Vec<(String, Rule)>, wanted: Language| {
        let keep = |rule: &Rule| family(rule.language) == wanted && !untested(rule);
        rules.into_iter().map(|(_, mut rule)| {
            rule.include.clear();
            rule.exclude.clear();
            rule
        }).filter(keep).collect::<Vec<_>>()
    };
    let on = |wanted: Language| examples.iter().filter(|example| family(rules[example.rule].1.language) == wanted).collect::<Vec<_>>();
    let mut rows = rows_of_typescript(&on(Language::TypeScript), unfiltered(load()?, Language::TypeScript), compiler, scratch)?;
    rows.extend(rows_of_java(&on(Language::Java), unfiltered(load()?, Language::Java)));
    rows.extend(rows_of_rust(&on(Language::Rust), unfiltered(load()?, Language::Rust)));
    rows.extend(rows_of_python(&on(Language::Python), unfiltered(load()?, Language::Python)));
    let failures = examples
        .iter()
        .filter_map(|example| {
            let (file, rule) = &rules[example.rule];
            let problem = verdict(example, &format!("custom/{}", rule.id), rule.language, &rows)?;
            let kind = if example.valid { "valid" } else { "invalid" };
            Some(format!("{file}: {}: {kind} example {}: {problem}", rule.id, example.index))
        })
        .collect();
    Ok(Outcome { failures, count: examples.len(), warnings })
}

/// `test-rules [--compiler <tsc of TypeScript 7>] <file or folder>...`: prints a line per failing example and exits
/// 1 when there is one; a rule file with a problem prints the problems and exits 2. A rule without an invalid
/// example, or whose examples ask for types when no compiler is given, gets a `warning:` line on stderr.
pub fn test_rules(args: &[String]) {
    let (compiler, args) = match args {
        [flag, compiler, rest @ ..] if flag == "--compiler" => (Some(PathBuf::from(compiler)), rest),
        _ => (None, args),
    };
    let arguments = crate::cli::Args::new("test-rules", args);
    if args.is_empty() {
        crate::cli::fail("test-rules: needs a rule file or folder");
    }
    args.iter().for_each(|arg| { arguments.positional(arg.clone()); });
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|since| since.as_nanos()).unwrap_or(0);
    let scratch = std::env::temp_dir().join(format!("nitpicker-rule-examples-{}-{started}", std::process::id()));
    let paths: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    let outcome = run(&paths, &scratch, compiler.as_deref());
    let _ = std::fs::remove_dir_all(&scratch);
    match outcome {
        Err(problems) => {
            problems.iter().for_each(|problem| println!("{problem}"));
            std::process::exit(crate::cli::args::USAGE);
        }
        Ok(Outcome { failures, count, warnings }) => {
            warnings.iter().for_each(|warning| eprintln!("warning: {warning}"));
            failures.iter().for_each(|failure| println!("{failure}"));
            eprintln!("{count} examples, {} failed", failures.len());
            if !failures.is_empty() {
                std::process::exit(crate::cli::args::CHECK_FAILED);
            }
        }
    }
}

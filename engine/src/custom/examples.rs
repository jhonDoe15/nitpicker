//! `test-rules`: each rule's `examples` are its tests. Every invalid snippet must give a finding of the rule, at each
//! `/*^*/` marker when it has any, and every valid snippet none. The snippets run as files through the same passes
//! as a project's files, with the rule's `files` globs left out. A plugin rule's examples run through its plugin, and
//! a plugin that stops on an example fails that example with the plugin's message.
mod java_text;
mod rows;

use super::language::Language;
use super::rule::Rule;
use java_text::java_text;
use rows::{rows_of_java, rows_of_python, rows_of_rust, rows_of_typescript};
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

fn extension(language: Language, snippet: &str) -> &'static str {
    let parses_as_ts = || {
        let allocator = oxc_allocator::Allocator::default();
        oxc_parser::Parser::new(&allocator, snippet, oxc_span::SourceType::ts())
            .parse()
            .diagnostics
            .is_empty()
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

/// Line and column (UTF-16 units, from 1) of the first code after each marker.
fn markers(text: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices(MARKER) {
        let rest = &text[at + MARKER.len()..];
        let start = at + MARKER.len() + (rest.len() - rest.trim_start().len());
        let before = &text[..start];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or_default().encode_utf16().count() + 1;
        found.push((line, column));
    }
    found
}

/// What is wrong with one example, if anything.
fn verdict(example: &Example, id: &str, rows: &[Row]) -> Option<String> {
    let path = example.path.display().to_string();
    let mine: Vec<&Row> = rows.iter().filter(|(file, _, _, _, _)| *file == path).collect();
    let broken: Vec<&&Row> = mine
        .iter()
        .filter(|(_, rule, _, _, _)| rule.starts_with('!') && (rule == "!parse" || rule[1..] == *id))
        .collect();
    let unread = mine.iter().find(|(_, rule, _, _, _)| rule == "!types");
    if let Some((_, rule, _, _, message)) = broken.first().map(|row| **row).or(unread.copied()) {
        return Some(format!(
            "{} ({rule}): {message}",
            if rule == "!parse" {
                "does not parse"
            } else {
                "the rule cannot run on it"
            }
        ));
    }
    let found: Vec<(usize, usize, &str)> = mine
        .iter()
        .filter(|(_, rule, _, _, _)| rule == id)
        .map(|(_, _, line, column, message)| (*line, *column, message.as_str()))
        .collect();
    let line_of = |(line, column): (usize, usize)| format!("{line}:{column}");
    if example.valid {
        let (line, column, message) = found.first()?;
        return Some(format!("gives a finding at {}: {message}", line_of((*line, *column))));
    }
    if found.is_empty() {
        return Some("gives no finding".into());
    }
    let missed: Vec<String> = markers(&example.text)
        .into_iter()
        .filter(|at| !found.iter().any(|(line, column, _)| (*line, *column) == *at))
        .map(line_of)
        .collect();
    if missed.is_empty() {
        return None;
    }
    let seen: Vec<String> = found
        .iter()
        .map(|(line, column, _)| line_of((*line, *column)))
        .collect();
    Some(format!(
        "gives no finding at the marker at {} (found at {})",
        missed.join(", "),
        seen.join(", ")
    ))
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
    let rules = load(paths)?;
    let untested = |rule: &Rule| is_untested(rule, compiler);
    let warnings = warnings_of(&rules, compiler);
    let mut examples = Vec::new();
    for (number, (_, rule)) in rules.iter().enumerate().filter(|(_, (_, rule))| !untested(rule)) {
        write_examples(number, rule, scratch, &mut examples)?;
    }
    let on = |family: Language| -> Result<(Vec<&Example>, Vec<Rule>), Vec<String>> {
        let mut unfiltered = load(paths)?;
        unfiltered.retain(|(_, rule)| rule.language.family() == family && !untested(rule));
        let examples = examples
            .iter()
            .filter(|example| rules[example.rule].1.language.family() == family);
        Ok((examples.collect(), unfiltered.into_iter().map(without_globs).collect()))
    };
    let (typescript, typescript_rules) = on(Language::TypeScript)?;
    let mut rows = rows_of_typescript(&typescript, typescript_rules, compiler, scratch)?;
    let (java, java_rules) = on(Language::Java)?;
    rows.extend(rows_of_java(&java, java_rules));
    let (rust, rust_rules) = on(Language::Rust)?;
    rows.extend(rows_of_rust(&rust, rust_rules));
    let (python, python_rules) = on(Language::Python)?;
    rows.extend(rows_of_python(&python, &python_rules));
    let failures = failures_of(&examples, &rules, &rows);
    Ok(Outcome {
        failures,
        count: examples.len(),
        warnings,
    })
}

fn is_untested(rule: &Rule, compiler: Option<&Path>) -> bool {
    rule.language == Language::TypeScript && rule.needs_types() && compiler.is_none()
}

fn warnings_of(rules: &[(String, Rule)], compiler: Option<&Path>) -> Vec<String> {
    rules
        .iter()
        .filter(|(_, rule)| is_untested(rule, compiler))
        .map(|(file, rule)| {
            format!(
                "{file}: {}: the examples ask for types and did not run; give --compiler",
                rule.id
            )
        })
        .collect()
}

fn failures_of(examples: &[Example], rules: &[(String, Rule)], rows: &[Row]) -> Vec<String> {
    examples
        .iter()
        .filter_map(|example| {
            let (file, rule) = &rules[example.rule];
            let problem = verdict(example, &format!("custom/{}", rule.id), rows)?;
            let kind = if example.valid { "valid" } else { "invalid" };
            Some(format!(
                "{file}: {}: {kind} example {}: {problem}",
                rule.id, example.index
            ))
        })
        .collect()
}

fn load(paths: &[PathBuf]) -> Result<Vec<(String, Rule)>, Vec<String>> {
    let loaded = super::load(paths);
    if !loaded.problems.is_empty() {
        return Err(loaded.problems.iter().map(ToString::to_string).collect());
    }
    for plugin in loaded.rules.iter().filter_map(|(_, rule)| rule.loaded.as_deref()) {
        plugin.keep_starting();
    }
    Ok(loaded.rules)
}

fn without_globs((_, mut rule): (String, Rule)) -> Rule {
    rule.include.clear();
    rule.exclude.clear();
    rule
}

/// Writes the examples of the rule with this number, each to a file of its own.
fn write_examples(number: usize, rule: &Rule, scratch: &Path, sink: &mut Vec<Example>) -> Result<(), Vec<String>> {
    let failed = |path: &Path, error: std::io::Error| vec![format!("{}: {error}", path.display())];
    let folder = scratch.join(format!("{number}-{}", rule.id));
    std::fs::create_dir_all(&folder).map_err(|error| failed(&folder, error))?;
    for (valid, kind, snippets) in [(false, "invalid", &rule.invalid), (true, "valid", &rule.valid)] {
        for (index, snippet) in (1..).zip(snippets) {
            let text = if rule.language == Language::Java {
                java_text(snippet, sink.len())
            } else {
                format!("{snippet}\n")
            };
            let path = folder.join(format!("{kind}-{index}.{}", extension(rule.language, snippet)));
            std::fs::write(&path, &text).map_err(|error| failed(&path, error))?;
            sink.push(Example {
                rule: number,
                valid,
                index,
                path,
                text,
            });
        }
    }
    Ok(())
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
    for arg in args {
        arguments.positional(arg.clone());
    }
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let scratch = std::env::temp_dir().join(format!("nitpicker-rule-examples-{}-{started}", std::process::id()));
    let paths: Vec<PathBuf> = args.iter().map(PathBuf::from).collect();
    let outcome = run(&paths, &scratch, compiler.as_deref());
    let _ = std::fs::remove_dir_all(&scratch);
    match outcome {
        Err(problems) => {
            for problem in &problems {
                println!("{problem}");
            }
            std::process::exit(crate::cli::args::USAGE);
        }
        Ok(Outcome {
            failures,
            count,
            warnings,
        }) => {
            for warning in &warnings {
                eprintln!("warning: {warning}");
            }
            for failure in &failures {
                println!("{failure}");
            }
            eprintln!("{count} examples, {} failed", failures.len());
            if !failures.is_empty() {
                std::process::exit(crate::cli::args::CHECK_FAILED);
            }
        }
    }
}

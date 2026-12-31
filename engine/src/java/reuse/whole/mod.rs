//! `java-reuse-rules`: the rules over the definitions of all Java and Kotlin files of a project (copied definitions,
//! names that collide, copies edited apart), over their functions (near duplicates, conditions, branches), and what
//! the files take from each other. It reads each file once for all of them.
mod baseline;
mod functions;
#[cfg(test)]
mod tests;

use super::definitions::{self, Definition};
use super::links::{Bindings, Entry, Index, Reexport, definition_key, imports_of};
use crate::cli::args;
use crate::engine::guard;
use crate::near::report::Read;
use crate::project::exceptions::Exceptions;
use crate::project::facts::{self, Import, Listed, Module, Package, Role};
use crate::project::rows::Row;
use baseline::Baseline;
use functions::Checked;
use rayon::iter::Either;
use rayon::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{self, Write};
use std::sync::OnceLock;

const COMMAND: &str = "java-reuse-rules";
const JAVA_COLLISION_FIX: &str = "Rename one, or use both by their fully qualified names.";

#[derive(Deserialize)]
struct Request {
    #[serde(default)]
    exceptions: Value,
    /// The folders of the build modules.
    packages: Vec<Package>,
    /// The project before the change, when the run compares with it.
    baseline: Option<Baseline>,
}

/// The line of a file.
#[derive(Deserialize)]
struct Line<'l> {
    path: String,
    display: String,
    module: String,
    /// The functions of a Kotlin file, which the engine does not parse itself.
    #[serde(borrow)]
    functions: Option<Vec<&'l RawValue>>,
}

struct Source {
    display: String,
    module: String,
    text: String,
    functions: Option<Result<Vec<Read>, String>>,
}

impl Source {
    fn read(line: &str) -> Source {
        let Line {
            path,
            display,
            module,
            functions,
        } = serde_json::from_str(line).unwrap_or_else(|problem| args::fail(&format!("{COMMAND}: {problem} in {line}")));
        Source {
            text: String::from_utf8_lossy(&args::read_bytes(&path)).into_owned(),
            functions: functions.map(|given| functions::given(&given, &display)),
            display,
            module,
        }
    }
}

/// A file as the rules in Node that read who imports what see it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsedModule {
    file: String,
    role: &'static str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    entry: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    public_names: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entry_name: Option<String>,
}

/// What one file adds to the facts of the project.
struct Part {
    module: UsedModule,
    definitions: Vec<Listed>,
    imports: Vec<Import>,
    reexports: Vec<Import>,
}

struct Answer {
    findings: Vec<Row>,
    modules: Vec<UsedModule>,
    imports: Vec<Import>,
    /// The files that hold benchmarks or helpers of tests although they are not under a test folder.
    test_code: Vec<String>,
    /// The files, as they are or as they were, whose definitions could not be read.
    unread: Vec<String>,
}

fn is_test_code(entry: &Entry) -> bool {
    static PATTERNS: OnceLock<[Regex; 2]> = OnceLock::new();
    let [library, module] = PATTERNS.get_or_init(|| {
        [
            r"^(?:org\.(?:junit|testng|hamcrest|assertj|mockito)|junit\.framework|kotlin\.test|io\.(?:kotest|mockk)|spock)\.",
            r"(?i)(?:^|[/._-])(?:test(?:s|ing|suite|kit)?|its?|e2e|perf|benchmarks?)(?:[._-][^/]*)?/(?:[^/]+/)*src/",
        ]
        .map(|pattern| Regex::new(pattern).expect("pattern"))
    });
    let imports = || entry.parsed.imports.iter().map(|import| import.path.as_str());
    imports().any(|path| path.starts_with("org.openjdk.jmh."))
        || imports().any(|path| library.is_match(path)) && module.is_match(entry.file)
}

/// `keeps_code` says whether the rule that compares edits runs, the only one to read the code of large definitions.
fn listed(bindings: &Bindings, at: usize, keeps_code: bool) -> Listed {
    let parsed = &bindings.entry.parsed;
    let definition = &parsed.definitions[at];
    let size = definition.end - definition.start;
    let keeps_tokens = keeps_code || !facts::copies::is_large_enough_for_clones(definition.lines, size);
    Listed {
        file: bindings.entry.file.to_string(),
        package: None,
        definition: facts::Definition {
            key: Some(definition_key(bindings, at)),
            exported: definition.exported,
            export_names: Some(definition.export_names.clone()),
            used_locally: definition.used_locally,
            entry: definition.entry == Some(true),
            ..compared(parsed, definition, keeps_tokens)
        },
    }
}

/// A definition with what a comparison of its code reads.
fn compared(parsed: &definitions::Definitions, definition: &Definition, keeps_code: bool) -> facts::Definition {
    let tokens = parsed.texts(definition).filter(|_| keeps_code);
    facts::Definition {
        name: definition.name.to_string(),
        qualifier: definition.qualifier.clone(),
        kind: definition.kind.into(),
        line: definition.line,
        lines: Some(definition.lines),
        tokens: tokens.map(ToString::to_string).collect(),
        size: Some(definition.end - definition.start),
        literal: definition.literal == Some(true),
        overloads: definition.overloads == Some(true),
        ..facts::Definition::default()
    }
}

fn part(index: &Index, entry: &Entry, keeps_code: bool) -> Part {
    let bindings = Bindings::of(index, entry);
    let definitions = &entry.parsed.definitions;
    let aliases = Reexport::all_of(&bindings);
    let public_names: Vec<String> = aliases.iter().map(|alias| alias.public_name.clone()).collect();
    let package = &entry.parsed.package_name;
    let entry_name = if package.is_empty() { entry.file } else { package };
    Part {
        module: UsedModule {
            file: entry.file.to_string(),
            role: "production",
            entry: definitions.iter().any(|definition| definition.entry == Some(true)),
            entry_name: (!public_names.is_empty()).then(|| entry_name.to_string()),
            public_names,
        },
        definitions: (0..definitions.len())
            .map(|at| listed(&bindings, at, keeps_code))
            .collect(),
        imports: imports_of(&bindings),
        reexports: aliases.into_iter().map(|alias| alias.import).collect(),
    }
}

fn findings(
    sources: &[facts::Source],
    imports: &[Import],
    exceptions: &Exceptions,
    baseline: Option<(&Baseline, &[Source])>,
) -> (Vec<Row>, Vec<String>) {
    let context = facts::Context {
        exceptions,
        duplicates_across_packages: false,
        siblings_across_packages: false,
    };
    let unread = RefCell::default();
    let fix = |importer: &str| importer.ends_with(".java").then(|| JAVA_COLLISION_FIX.to_string());
    let mut rows = facts::copies::duplicate_definitions(sources, &context, None);
    rows.extend(facts::collisions::name_collisions(sources, imports, &context, fix));
    if let Some((baseline, files)) = baseline {
        let read = baseline.reader(files, &unread);
        rows.extend(facts::siblings::edited_siblings(sources, &context, read));
    }
    (facts::unique(rows), unread.into_inner())
}

fn answer<'f>(files: &'f [Source], request: &Request, exceptions: &Exceptions) -> Answer {
    let read = |source: &'f Source| {
        let read = || definitions::read(&source.text, source.display.ends_with(".kt"));
        let entry = |parsed| Entry {
            file: &source.display,
            module: &source.module,
            parsed,
        };
        let parsed = guard::file(COMMAND, &source.display, read);
        parsed.map(entry).map_err(|_| source.display.clone())
    };
    let (mut unread, entries): (Vec<String>, Vec<Entry>) = files.par_iter().map(read).partition_map(Either::from);
    let index = Index::of(&entries);
    let keeps_code = request.baseline.is_some();
    let parts: Vec<Part> = entries
        .par_iter()
        .map(|entry| part(&index, entry, keeps_code))
        .collect();
    let test_code = entries.iter().filter(|entry| is_test_code(entry));
    let test_code = test_code.map(|entry| entry.file.to_string()).collect();
    let (mut modules, mut listed) = (Vec::new(), Vec::new());
    let (mut imports, mut reexports) = (Vec::new(), Vec::new());
    for part in parts {
        modules.push(part.module);
        listed.extend(part.definitions);
        imports.extend(part.imports);
        reexports.extend(part.reexports);
    }
    imports.extend(reexports);
    let roles: Vec<Module> = (modules.iter())
        .map(|module| Module {
            file: module.file.clone(),
            role: Role::Production,
        })
        .collect();
    let mut sources = facts::sources(listed, &roles, &request.packages);
    facts::mark_used(&mut sources, &imports);
    let baseline = request.baseline.as_ref().map(|baseline| (baseline, files));
    let (findings, unread_before) = findings(&sources, &imports, exceptions, baseline);
    unread.extend(unread_before);
    Answer {
        findings,
        modules,
        imports,
        test_code,
        unread,
    }
}

fn write_answer(answer: &Answer, checked: &Checked, out: &mut dyn Write) -> io::Result<()> {
    for line in &checked.lines {
        writeln!(out, "{line}")?;
    }
    let last = json!({
        "findings": answer.findings,
        "modules": answer.modules,
        "imports": answer.imports,
        "unread": answer.unread,
        "unreadFunctions": checked.unread,
        "functions": checked.functions,
        "nearDuplicateFailures": checked.near_duplicate_failure.as_slice(),
        "conditionFailures": checked.condition_failure.as_slice(),
    });
    writeln!(out, "{last}")?;
    out.flush()
}

/// `java-reuse-rules --in <file> --out <file>`: the first line of the input is the request, each other line a file.
pub fn run(rest: &[String]) {
    let (input, out) = crate::cli::in_and_out(COMMAND, rest);
    let text = args::read(&input);
    let lines: Vec<&str> = text.lines().collect();
    let Some((first, listed)) = lines.split_first() else {
        args::fail(&format!("{COMMAND}: the input is empty"))
    };
    let request: Request = args::json(COMMAND, first);
    let exceptions = Exceptions::read(&request.exceptions).unwrap_or_else(|problem| args::fail(&problem));
    let files: Vec<Source> = listed.par_iter().map(|line| Source::read(line)).collect();
    drop(text);
    let answer = answer(&files, &request, &exceptions);
    let checked = functions::checked(files, &answer.test_code, &exceptions);
    let mut sink = args::sink(Some(&out));
    crate::cli::typescript::write_header(&mut sink, COMMAND);
    write_answer(&answer, &checked, &mut sink)
        .unwrap_or_else(|problem| args::fail(&format!("cannot write: {problem}")));
}

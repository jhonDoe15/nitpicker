//! Rules a project writes in YAML or JSON files, without Rust: read, checked and compiled once per run.
pub mod examples;
pub mod java;
pub mod language;
pub mod matcher;
pub mod plugin;
pub mod printer;
pub mod rule;
pub mod rust;
mod tree;
pub mod typescript;

use rule::Rule;
use std::path::{Path, PathBuf};
use tree::At;

pub const EXTENSIONS: &[&str] = &["yaml", "yml", "json"];

/// A `files` glob as a regular expression over a path with forward slashes: `**/` any folders, `*` any part of
/// one name, `?` one letter, `{a,b}` either, `[...]` a class.
pub(crate) fn glob(pattern: &str) -> regex::Regex {
    let mut source = String::from("^");
    let mut rest = pattern.trim_start_matches("./");
    while let Some(letter) = rest.chars().next() {
        let (piece, used) = match letter {
            '*' if rest.starts_with("**/") => ("(?:.*/)?".to_string(), 3),
            '*' if rest.starts_with("**") => (".*".to_string(), 2),
            '*' => ("[^/]*".to_string(), 1),
            '?' => ("[^/]".to_string(), 1),
            '{' if rest.contains('}') => {
                let close = rest.find('}').unwrap_or_default();
                let options: Vec<String> = rest[1..close].split(',').map(regex::escape).collect();
                (format!("(?:{})", options.join("|")), close + 1)
            }
            '[' if rest.contains(']') => {
                let close = rest.find(']').unwrap_or_default();
                let inner = rest[1..close].replace('\\', "\\\\");
                let inner = inner.strip_prefix('!').map_or(inner.clone(), |rest| format!("^{rest}"));
                (format!("[{inner}]"), close + 1)
            }
            other => (regex::escape(&other.to_string()), other.len_utf8()),
        };
        source.push_str(&piece);
        rest = &rest[used..];
    }
    source.push('$');
    regex::Regex::new(&source)
        .unwrap_or_else(|_| regex::Regex::new(&format!("^{}$", regex::escape(pattern))).expect("escaped glob"))
}

/// The path a `files` glob is matched against: forward slashes, relative to the working folder when inside it.
pub(crate) fn shown(path: &str) -> String {
    shown_in(path, &[])
}

/// As `shown`, relative to the first of `roots` that holds the path in place of the working folder; none: as `shown`.
pub(crate) fn shown_in(path: &str, roots: &[PathBuf]) -> String {
    static HERE: std::sync::LazyLock<Option<PathBuf>> = std::sync::LazyLock::new(|| std::env::current_dir().ok());
    let here: Vec<&Path> = if roots.is_empty() {
        HERE.as_deref().into_iter().collect()
    } else {
        roots.iter().map(PathBuf::as_path).collect()
    };
    let relative = here.iter().find_map(|base| {
        Path::new(path)
            .strip_prefix(base)
            .ok()
            .map(|inside| inside.display().to_string())
    });
    relative
        .unwrap_or_else(|| path.to_string())
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string()
}

/// Whether a rule with these `files` globs runs on the path `shown` gave.
pub(crate) fn applies(include: &[regex::Regex], exclude: &[regex::Regex], path: &str) -> bool {
    (include.is_empty() || include.iter().any(|pattern| pattern.is_match(path)))
        && !exclude.iter().any(|pattern| pattern.is_match(path))
}

/// A problem with a rule file, shown as `file:line:column: message`.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    pub file: String,
    pub at: At,
    pub message: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            out,
            "{}:{}:{}: {}",
            self.file, self.at.line, self.at.column, self.message
        )
    }
}

/// The largest plugin file a rule may name.
const LARGEST_PLUGIN: u64 = 32 << 20;

/// Reads the plugin a rule names, relative to its rule file, compiled once however many rules name it.
fn plugin_of(
    rule_file: &Path,
    written: &str,
    compiled: &mut Vec<(PathBuf, std::sync::Arc<plugin::Plugin>)>,
) -> Result<std::sync::Arc<plugin::Plugin>, String> {
    use std::io::Read;
    if Path::new(written).has_root() || Path::new(written).is_absolute() {
        return Err(format!(
            "the plugin path `{written}` is absolute; write it relative to the rule file"
        ));
    }
    let path = rule_file.parent().unwrap_or(Path::new(".")).join(written);
    let shown = path.display();
    let real = path
        .canonicalize()
        .map_err(|error| format!("cannot read the plugin {shown}: {error}"))?;
    if let Some((_, plugin)) = compiled.iter().find(|(seen, _)| *seen == real) {
        return Ok(plugin.clone());
    }
    if !real.is_file() {
        return Err(format!("the plugin {shown} is not a file"));
    }
    let mut bytes = Vec::new();
    let file = std::fs::File::open(&real).map_err(|error| format!("cannot read the plugin {shown}: {error}"))?;
    file.take(LARGEST_PLUGIN + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read the plugin {shown}: {error}"))?;
    if bytes.len() as u64 > LARGEST_PLUGIN {
        return Err(format!(
            "the plugin {shown} is larger than {} MiB",
            LARGEST_PLUGIN >> 20
        ));
    }
    let plugin = std::sync::Arc::new(
        plugin::Plugin::load(&bytes).map_err(|problem| format!("the plugin {shown} cannot run: {problem}"))?,
    );
    compiled.push((real, plugin.clone()));
    Ok(plugin)
}

/// Loads the plugin of a plugin rule, whose match must name the kinds of node it offers the plugin.
fn attach(
    rule_file: &Path,
    rule: &mut Rule,
    compiled: &mut Vec<(PathBuf, std::sync::Arc<plugin::Plugin>)>,
) -> Result<(), (At, String)> {
    let Some((written, at)) = rule.plugin.clone() else {
        return Ok(());
    };
    let typed = rule.language == language::Language::TypeScript;
    let kinds = match rule.language {
        language::Language::Java => rule.kinds(&|source| {
            java::pattern::compile(source)
                .ok()?
                .kinds()
                .map(|kinds| kinds.into_iter().map(str::to_string).collect())
        }),
        _ => rule.kinds(&|source| typescript::pattern_kinds(source, typed)),
    };
    if kinds.is_none_or(|kinds| kinds.is_empty()) {
        return Err((
            at,
            "a plugin rule's `match` names the kinds of node the plugin is offered, with `kind` or a pattern".into(),
        ));
    }
    rule.loaded = Some(plugin_of(rule_file, &written, compiled).map_err(|problem| (at, problem))?);
    Ok(())
}

pub struct Loaded {
    pub rules: Vec<(String, Rule)>,
    pub problems: Vec<Problem>,
    /// Files found in rules folders that are not rules, left out.
    pub skipped: Vec<String>,
}

/// Collects the rule files named and those found under the folders named, each with whether it was found by
/// walking a folder. Dot folders, `node_modules` and cache folders marked by a `CACHEDIR.TAG` file, such as Cargo's
/// `target`, are not walked.
fn collect(path: &Path, found: &mut Vec<(PathBuf, bool)>, problems: &mut Vec<Problem>) {
    if path.is_file() {
        found.push((path.to_path_buf(), false));
        return;
    }
    if !path.is_dir() {
        let file = path.display().to_string();
        problems.push(Problem {
            file,
            at: At { line: 1, column: 1 },
            message: "no such file or folder".into(),
        });
        return;
    }
    let skipped = |entry: &walkdir::DirEntry| {
        let name = entry.file_name().to_string_lossy();
        let folder = entry.depth() > 0 && entry.file_type().is_dir();
        folder && (name.starts_with('.') || name == "node_modules" || entry.path().join("CACHEDIR.TAG").is_file())
    };
    let mut listed: Vec<PathBuf> = walkdir::WalkDir::new(path)
        .follow_links(true)
        .into_iter()
        .filter_entry(|entry| !skipped(entry))
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
        .filter(|file| rule_file(file))
        .collect();
    listed.sort();
    found.extend(listed.into_iter().map(|file| (file, true)));
}

/// Whether a file found in a rules folder reads as a rule rather than another JSON or YAML file kept there, such as
/// a `package.json` or CI settings: a map with a rule key other than the ones common elsewhere.
fn looks_like_rule(document: &tree::Item) -> bool {
    matches!(
        &document.value,
        tree::Value::Map(entries) if entries.iter().any(|(key, _, _)| RULE_ONLY_KEYS.contains(&key.as_str()))
    )
}

/// The keys that tell a rule file from other JSON and YAML: every rule key but `files`, `labels` and `$schema`.
const RULE_ONLY_KEYS: &[&str] = &[
    "id", "language", "message", "severity", "match", "define", "where", "report", "examples", "plugin",
];

fn rule_file(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    EXTENSIONS.contains(&extension.as_str())
}

/// Reads every rule file named or found under the folders named, and keeps the rules that have no problem.
pub fn load(paths: &[PathBuf]) -> Loaded {
    let (mut files, mut problems) = (Vec::new(), Vec::new());
    for path in paths {
        collect(path, &mut files, &mut problems);
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|(file, _)| seen.insert(file.canonicalize().unwrap_or_else(|_| file.clone())));
    let (mut rules, mut plugins, mut skipped): (Vec<(String, Rule)>, _, _) = (Vec::new(), Vec::new(), Vec::new());
    for (path, walked) in files {
        let file = path.display().to_string();
        let mut problem = |at: At, message: String| {
            problems.push(Problem {
                file: file.clone(),
                at,
                message,
            });
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                problem(At { line: 1, column: 1 }, format!("cannot read the file: {error}"));
                continue;
            }
        };
        let json = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
        let read = tree::read(&text, json);
        if walked && read.as_ref().is_ok_and(|(document, _)| !looks_like_rule(document)) {
            skipped.push(file);
            continue;
        }
        let read =
            read.map_err(|problem| vec![problem])
                .and_then(|(document, mut found)| match rule::read(&document) {
                    Ok(rule) if found.is_empty() => Ok(rule),
                    Ok(_) => Err(found),
                    Err(more) => {
                        found.extend(more);
                        Err(found)
                    }
                });
        let read = read.and_then(|mut rule| {
            attach(&path, &mut rule, &mut plugins)
                .map(|()| rule)
                .map_err(|problem| vec![problem])
        });
        match read {
            Ok(rule) => match rules.iter().find(|(_, seen)| seen.id == rule.id) {
                Some((other, seen)) => problem(
                    rule.at,
                    format!(
                        "rule id `{}` is also used by {other}:{}:{}",
                        rule.id, seen.at.line, seen.at.column
                    ),
                ),
                None => rules.push((file.clone(), rule)),
            },
            Err(found) => found.into_iter().for_each(|(at, message)| problem(at, message)),
        }
    }
    problems.sort();
    Loaded {
        rules,
        problems,
        skipped,
    }
}

/// What a caller needs to know of a rule to run it and report its findings.
fn described(file: &str, rule: &Rule) -> serde_json::Value {
    let severity = match rule.severity {
        rule::Severity::Error => "error",
        rule::Severity::Warning => "warning",
    };
    serde_json::json!({
        "file": file,
        "id": rule.id,
        "language": rule.language.name(),
        "severity": severity,
        "labels": rule.labels,
        "types": rule.language == language::Language::TypeScript && rule.needs_types(),
        "plugin": plugin_shown(file, rule),
        "interface": rule.loaded.as_deref().map(plugin::Plugin::interface),
    })
}

/// The plugin a plugin rule names, as a path from where the run started.
fn plugin_shown(file: &str, rule: &Rule) -> Option<String> {
    let (written, _) = rule.plugin.as_ref()?;
    let joined = Path::new(file).parent().unwrap_or(Path::new("")).join(written);
    let mut parts: Vec<std::path::Component> = Vec::new();
    for part in joined.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir if matches!(parts.last(), Some(std::path::Component::Normal(_))) => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    Some(parts.iter().collect::<PathBuf>().display().to_string())
}

/// `check-rules [--json] <file or folder>...`: prints each problem as `file:line:column: message` and exits 2 when
/// there is one, else prints how many rules it read and exits 0. With `--json` it also prints, when there is no
/// problem, one JSON array of the rules: file, id, language, severity, labels, whether it asks for types, and for a
/// plugin rule its plugin and the interface version the plugin is built for (both `null` for other rules). Without
/// `--json`, each plugin rule gets a line on stderr naming its plugin and interface version.
pub fn check_rules(args: &[String]) {
    let json = args.first().is_some_and(|arg| arg == "--json");
    let args = if json { &args[1..] } else { args };
    let arguments = crate::cli::Args::new("check-rules", args);
    if args.is_empty() {
        crate::cli::fail("check-rules: needs a rule file or folder");
    }
    for arg in args {
        arguments.positional(arg.clone());
    }
    let loaded = load(&args.iter().map(PathBuf::from).collect::<Vec<_>>());
    if json && loaded.problems.is_empty() {
        let rules = loaded.rules.iter().map(|(file, rule)| described(file, rule)).collect();
        println!("{}", serde_json::Value::Array(rules));
    }
    for problem in &loaded.problems {
        println!("{problem}");
    }
    if !loaded.problems.is_empty() {
        std::process::exit(crate::cli::args::USAGE);
    }
    if !json {
        for (file, rule) in &loaded.rules {
            if let (Some(shown), Some(plugin)) = (plugin_shown(file, rule), rule.loaded.as_deref()) {
                eprintln!("{file}: {}: plugin {shown}, interface {}", rule.id, plugin.interface());
            }
        }
    }
    if !loaded.skipped.is_empty() {
        let count = loaded.skipped.len();
        eprintln!(
            "left out {count} {} with no rule key such as `id` or `match`: {}",
            if count == 1 { "file" } else { "files" },
            loaded.skipped.join(", ")
        );
    }
    let files = loaded
        .rules
        .iter()
        .map(|(file, _)| file)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    eprintln!("{} rules in {files} files, no problems", loaded.rules.len());
}

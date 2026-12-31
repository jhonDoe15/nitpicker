//! `list-rules [--language java|typescript|rust] [--json] [--custom-rules <path>]...`: every rule `--rules` can name, with
//! its language, the group it runs in and what it needs besides the source text.
use std::fmt::Write as _;

mod descriptions;

use super::args::{self, Args};
use crate::{custom, java, typescript};
use descriptions::Table;
use serde_json::json;
use std::path::PathBuf;

struct Entry {
    id: String,
    language: &'static str,
    group: &'static str,
    needs: Vec<&'static str>,
    description: Option<String>,
}

const GROUPS: &[(&str, &str)] = &[
    (
        "_ErrorProne",
        "every Error Prone check below; name a check to run only it",
    ),
    (
        "_SpotBugs",
        "every SpotBugs and Find Security Bugs pattern below; name a pattern to run only it",
    ),
    (
        "_XPath",
        "the rules of the --xpath-rules file; name a rule to run only it",
    ),
];

const DEVELOPMENT: &[(&str, &str)] = &[
    (
        "_CallAudit",
        "compares the calls the engine resolves with the class files of --audit-calls",
    ),
    (
        "_JavacNames",
        "the names javac makes up for lambdas, anonymous and local classes",
    ),
    (
        "_JavacLint",
        "javac -Xlint:rawtypes, deprecation, removal and cast warnings",
    ),
    ("_PmdTree", "writes PMD's tree of each file (--debug tree-out=<folder>)"),
    ("_ReceiverTypes", "counts the receiver types the engine resolves"),
    ("_Calls", "the method each call resolves to"),
    ("_Types", "the type of each expression"),
];

fn entry(
    id: impl Into<String>,
    language: &'static str,
    group: &'static str,
    needs: Vec<&'static str>,
    description: Option<String>,
) -> Entry {
    Entry {
        id: id.into(),
        language,
        group,
        needs,
        description,
    }
}

fn java_entries() -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for rule in java::Java::built_in().iter().filter(|rule| seen.insert(rule.id())) {
        let id = rule.id();
        let needs = if rule.needs_project() {
            vec!["classpath"]
        } else {
            Vec::new()
        };
        let described = |table: &[(&str, &str)]| {
            let found = table.iter().find(|(name, _)| *name == id);
            found.map(|(_, text)| text.to_string())
        };
        let (group, description) = match (described(GROUPS), described(DEVELOPMENT)) {
            (Some(text), _) => ("group", Some(text)),
            (_, Some(text)) => ("development", Some(text)),
            _ => ("engine", Table::Java.of(id).map(String::from)),
        };
        entries.push(entry(id, "java", group, needs, description));
    }
    let queries = Some(GROUPS[2].1.to_string());
    entries.push(entry(java::XPATH_RULES, "java", "group", Vec::new(), queries));
    entries.extend(error_prone_entries(|check| seen.contains(check)));
    entries.extend(java::spotbugs::patterns().map(|pattern| {
        let description = Table::SpotBugs.of(pattern).map(String::from);
        entry(pattern, "java", "_SpotBugs", vec!["classpath"], description)
    }));
    entries.extend(
        java::pmd::rules::listed(&crate::engine::request::Request::from_settings())
            .into_iter()
            .map(|(name, message)| entry(name, "java", "_XPath", Vec::new(), Some(message))),
    );
    entries
}

/// Every Error Prone check once, with the other names it reports under.
fn error_prone_entries(is_engine_rule: impl Fn(&str) -> bool) -> Vec<Entry> {
    let mut checks: Vec<Vec<&'static str>> = Vec::new();
    for names in java::errorprone::checks() {
        let Some(known) = checks.iter_mut().find(|known| known[0] == names[0]) else {
            checks.push(names.to_vec());
            continue;
        };
        let new: Vec<&str> = names.iter().copied().filter(|name| !known.contains(name)).collect();
        known.extend(new);
    }
    let described = |names: Vec<&'static str>| {
        let (main, also) = (names[0], &names[1..]);
        let shadowed = is_engine_rule(main)
            .then(|| format!("--rules {main} runs the engine rule; --errorprone-only {main} runs this check"));
        let also = (!also.is_empty()).then(|| format!("also reported as {}", also.join(", ")));
        let text = Table::ErrorProne.of(main).map(String::from);
        let known: Vec<String> = [text, also, shadowed].into_iter().flatten().collect();
        let description = (!known.is_empty())
            .then(|| known.join("; "))
            .filter(|text| !text.is_empty());
        entry(main, "java", "_ErrorProne", vec!["classpath"], description)
    };
    checks.into_iter().map(described).collect()
}

fn typescript_entries() -> Vec<Entry> {
    let mut entries: Vec<Entry> = typescript::rules::known()
        .map(|(name, _)| name)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|name| {
            let needs = if typescript::rules::typed::is_typed(name) {
                vec!["types"]
            } else {
                Vec::new()
            };
            entry(
                name,
                "typescript",
                "typescript-lint",
                needs,
                Table::TypeScript.of(name).map(String::from),
            )
        })
        .collect();
    let typed = |name: &&'static str| {
        entry(
            *name,
            "typescript",
            "typescript-typed",
            vec!["types"],
            Table::TypeScript.of(name).map(String::from),
        )
    };
    entries.extend(typescript::typed::CHECKS.iter().map(typed));
    entries
}

fn custom_entries(paths: &[PathBuf]) -> Vec<Entry> {
    let loaded = custom::load(paths);
    if let Some(problem) = loaded.problems.first() {
        args::fail(&format!("list-rules: {problem}"));
    }
    loaded
        .rules
        .into_iter()
        .map(|(_, rule)| {
            let language = match rule.language {
                custom::language::Language::Java => "java",
                custom::language::Language::Python => "python",
                custom::language::Language::Rust => "rust",
                _ => "typescript",
            };
            entry(
                format!("custom/{}", rule.id),
                language,
                "custom",
                Vec::new(),
                Some(rule.message),
            )
        })
        .collect()
}

pub fn list(rest: &[String]) {
    let mut arguments = Args::new("list-rules", rest);
    let mut language: Option<String> = None;
    let mut as_json = false;
    let mut custom_paths = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--language" => language = Some(arguments.value("--language")),
            "--json" => as_json = true,
            "--custom-rules" => custom_paths.push(PathBuf::from(arguments.value("--custom-rules"))),
            _ => arguments.unknown(&argument),
        }
    }
    let mut entries = custom_entries(&custom_paths);
    match language.as_deref() {
        None => {
            entries.extend(java_entries());
            entries.extend(typescript_entries());
        }
        Some("java") => entries.extend(java_entries()),
        Some("typescript" | "javascript") => entries.extend(typescript_entries()),
        Some("rust" | "python") => {}
        Some(other) => args::fail(&format!(
            "list-rules: --language is java, typescript, rust or python, not {other:?}"
        )),
    }
    let wanted = language
        .as_deref()
        .map(|name| if name == "javascript" { "typescript" } else { name });
    entries.retain(|entry| wanted.is_none_or(|name| entry.language == name));
    let mut text = String::new();
    if as_json {
        let listed: Vec<serde_json::Value> = entries
            .iter()
            .map(|entry| {
                let mut value =
                    json!({ "id": entry.id, "language": entry.language, "group": entry.group, "needs": entry.needs });
                if let Some(description) = &entry.description {
                    value["description"] = json!(description);
                }
                value
            })
            .collect();
        text = format!("{}\n", serde_json::Value::Array(listed));
    } else {
        for entry in &entries {
            let description = entry.description.as_deref().unwrap_or("");
            let _ = writeln!(
                text,
                "{}\t{}\t{}\t{}\t{description}",
                entry.id,
                entry.language,
                entry.group,
                entry.needs.join(",")
            );
        }
    }
    let _ = std::io::Write::write_all(&mut std::io::stdout().lock(), text.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built_in() -> Vec<Entry> {
        java_entries().into_iter().chain(typescript_entries()).collect()
    }

    #[test]
    fn every_rule_outside_development_has_a_description() {
        let missing: Vec<String> = built_in()
            .iter()
            .filter(|entry| entry.group != "development" && entry.description.as_deref().is_none_or(str::is_empty))
            .map(|entry| format!("{} ({})", entry.id, entry.group))
            .collect();
        assert!(
            missing.is_empty(),
            "add a line to engine/src/cli/rules/descriptions/*.tsv for: {}",
            missing.join(", ")
        );
    }

    #[test]
    fn every_built_in_rule_has_a_line_of_its_own() {
        let mut missing: Vec<String> = java::errorprone::checks()
            .map(|names| names[0])
            .filter(|name| Table::ErrorProne.of(name).is_none())
            .map(String::from)
            .collect();
        missing.extend(
            java::spotbugs::patterns()
                .filter(|name| Table::SpotBugs.of(name).is_none())
                .map(String::from),
        );
        missing.extend(
            typescript::rules::known()
                .map(|(name, _)| name)
                .chain(typescript::typed::CHECKS.iter().copied())
                .filter(|name| Table::TypeScript.of(name).is_none())
                .map(String::from),
        );
        assert!(
            missing.is_empty(),
            "add a line to engine/src/cli/rules/descriptions/*.tsv for: {}",
            missing.join(", ")
        );
    }

    #[test]
    fn every_description_line_names_a_listed_rule() {
        let listed: std::collections::HashSet<String> = built_in().into_iter().map(|entry| entry.id).collect();
        let stale: Vec<String> = descriptions::TABLES
            .iter()
            .flat_map(|table| table.lines().map(move |(name, _)| (*table, name)))
            .filter(|(_, name)| !listed.contains(*name))
            .map(|(table, name)| format!("{table:?}: {name}"))
            .collect();
        assert!(
            stale.is_empty(),
            "lines for rules list-rules does not list: {}",
            stale.join(", ")
        );
    }
}

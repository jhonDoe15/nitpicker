//! What the policy asks of plain JavaScript: an entry whose rules differ there becomes one for the TypeScript files
//! and one for the JavaScript files of the project.
use super::Entry;
use super::json::Json;
use crate::typescript::lint_config::Ordered;
use regex::Regex;
use std::sync::LazyLock;

const TYPESCRIPT_FILES: &str = "**/*.{ts,mts,cts}";
const JAVASCRIPT_FILES: &str = "**/*.{js,mjs,cjs,jsx}";
const DROPPED_RULES: [&str; 3] = [
    "@typescript-eslint/consistent-type-definitions",
    "@typescript-eslint/consistent-type-imports",
    "@typescript-eslint/no-require-imports",
];
const SELECTOR_RULES: [&str; 2] = ["no-restricted-syntax", "nitpicker/no-null"];
/// Rules that also read the types in JSDoc comments, or the exports of CommonJS, each with the option for it.
const JAVASCRIPT_OPTIONS: [(&str, &str); 7] = [
    ("nitpicker/no-comments", "jsdocTypes"),
    ("nitpicker/no-unknown-in-domain", "jsdoc"),
    ("nitpicker/no-tri-state-boolean", "jsdoc"),
    ("nitpicker/no-boolean-flag-parameter", "jsdoc"),
    ("nitpicker/no-compatibility-shim", "jsdoc"),
    ("nitpicker/no-handwritten-boundary-guard", "jsdoc"),
    ("nitpicker/report-module-load-effects", "commonJsExports"),
];
const PROPERTY_ASSIGNMENT: &str = "AssignmentExpression[left.type='MemberExpression']";
/// An assignment to `exports` is how a CommonJS module exports.
const NO_EXPORT: &str = ":not([left.object.name='exports'])\
    :not([left.object.name='module'][left.property.name='exports'])\
    :not([left.object.object.name='module'][left.object.property.name='exports'])";
static TYPESCRIPT_SYNTAX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)TS[A-Z]").expect("the pattern is constant"));

fn selector_of(restriction: &Json) -> &str {
    let selector = restriction.text().or_else(|| restriction.field("selector")?.text());
    selector.unwrap_or_default()
}

fn restriction(written: Json) -> Json {
    if selector_of(&written) != PROPERTY_ASSIGNMENT {
        return written;
    }
    let selector = Json::Text(format!("{PROPERTY_ASSIGNMENT}{NO_EXPORT}"));
    match written {
        Json::Object(mut fields) => {
            fields.set("selector", selector);
            Json::Object(fields)
        }
        _ => selector,
    }
}

fn is_on(severity: &Json) -> bool {
    severity.text().is_some_and(|text| text == "error" || text == "warn")
}

/// The setting of a rule in JavaScript, and whether it is another one there.
fn setting(rule: &str, written: Json) -> (Json, bool) {
    let option = JAVASCRIPT_OPTIONS.iter().find(|(name, _)| *name == rule);
    match (written, option) {
        (Json::List(items), _) if SELECTOR_RULES.contains(&rule) => {
            let before: Vec<String> = items.iter().map(|item| selector_of(item).to_string()).collect();
            let mut items = items.into_iter();
            let severity = items.next();
            let kept = items
                .filter(|item| !TYPESCRIPT_SYNTAX.is_match(selector_of(item)))
                .map(restriction);
            let items: Vec<Json> = severity.into_iter().chain(kept).collect();
            let is_other = !items.iter().map(selector_of).eq(before.iter().map(String::as_str));
            (Json::List(items), is_other)
        }
        (severity, Some((_, option))) if is_on(&severity) => {
            let options = Json::Object(Ordered(vec![(option.to_string(), Json::from(true))]));
            (Json::List(vec![severity, options]), true)
        }
        (written, _) => (written, false),
    }
}

fn only_for(mut entry: Entry, files: &str) -> Entry {
    let files = Json::from(files);
    entry.scope.files = Some(match entry.scope.files {
        None => vec![files],
        Some(patterns) => patterns
            .into_iter()
            .map(|pattern| match pattern {
                Json::List(mut all) => {
                    all.push(files.clone());
                    Json::List(all)
                }
                pattern => Json::List(vec![pattern, files.clone()]),
            })
            .collect(),
    });
    entry
}

pub fn entries(entry: Entry) -> Vec<Entry> {
    let mut is_other = false;
    let mut rules = Vec::with_capacity(entry.rules.0.len());
    for (rule, written) in &entry.rules.0 {
        if DROPPED_RULES.contains(&rule.as_str()) {
            is_other = true;
            continue;
        }
        let (setting, differs) = setting(rule, written.clone());
        is_other |= differs;
        rules.push((rule.clone(), setting));
    }
    if !is_other {
        return vec![entry];
    }
    let javascript = Entry {
        rules: Ordered(rules),
        ..entry.clone()
    };
    vec![
        only_for(entry, TYPESCRIPT_FILES),
        only_for(javascript, JAVASCRIPT_FILES),
    ]
}

//! Whether a class, or the first test of a job, may be switched off by a profile, a condition or a setting.
use super::settings::Settings;
use crate::engine::source::{SourceFile, Up, children, named_children, walk};
use crate::java::fields::Fields;
use crate::java::helpers::{declarators, modifiers};
use crate::java::types::project::JavaProject;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use tree_sitter::Node;

pub const SCHEDULING: &str = "EnableScheduling";
/// An annotation that loads a class or bean only in some contexts.
pub static CONDITIONAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"@(?:[\w.]+\.)?(?:Profile|Conditional\w*)\b").expect("pattern"));

static KEYS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b(?:name|value)\s*=\s*"([^"]+)"|\(\s*"([^"]+)"\s*\)"#).expect("pattern"));
static PREFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bprefix\s*=\s*"([^"]+)""#).expect("pattern"));
static HAVING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\bhavingValue\s*=\s*"([^"]*)""#).expect("pattern"));
static MATCHES_MISSING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bmatchIfMissing\s*=\s*true\b").expect("pattern"));
static SWITCH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)enable|disable|active|running|paused|shutdown|mode|profile|configured").expect("pattern")
});
static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@(?:[\w.]+\.)?([A-Z]\w*)").expect("pattern"));
static VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"@Value\(\s*"([^"]+)"\s*\)"#).expect("pattern"));

pub fn annotations<'t>(file: &SourceFile, declaration: Node<'t>) -> Vec<(String, Node<'t>)> {
    let written = modifiers(declaration).map_or_default(children);
    let named = |node: Node<'t>| {
        let name = file.text_of(node.field("name")?);
        Some((name.rsplit('.').next().unwrap_or(name).to_string(), node))
    };
    let annotation = |node: &Node| matches!(node.kind(), "annotation" | "marker_annotation");
    written.into_iter().filter(annotation).filter_map(named).collect()
}

/// Whether `@ConditionalOnProperty` surely holds.
fn property_holds(settings: &Settings, annotation: &str) -> bool {
    let arguments = annotation.find('(').map_or("", |start| &annotation[start..]);
    let Some(key) = KEYS.captures(arguments).and_then(|found| found.get(1).or(found.get(2))) else {
        return false;
    };
    let key = match PREFIX.captures(arguments) {
        Some(prefix) => format!("{}.{}", prefix[1].trim_end_matches('.'), key.as_str()),
        None => key.as_str().to_string(),
    };
    let having = HAVING.captures(arguments).map(|found| found[1].to_string());
    let missing = MATCHES_MISSING
        .is_match(arguments)
        .then_some(having.as_deref().unwrap_or("true"));
    let holds = |value: &String| match &having {
        Some(having) if !having.is_empty() => value.eq_ignore_ascii_case(having),
        _ => !["false", "off", "no", ""].contains(&value.to_lowercase().as_str()),
    };
    settings
        .values(&key, missing)
        .is_some_and(|values| values.iter().all(holds))
}

/// Whether an annotation of the project itself brings a condition along, at any depth.
fn hides_a_condition(project: &JavaProject, name: &str) -> bool {
    let mut names = vec![name.to_string()];
    let mut next = 0;
    while next < names.len() {
        for text in annotation_texts(project, &names[next]) {
            if CONDITIONAL.is_match(&text) {
                return true;
            }
            let marks: BTreeSet<&str> = MARK
                .captures_iter(&text)
                .map(|found| found.extract::<1>().1[0])
                .collect();
            let new: Vec<String> = marks
                .into_iter()
                .filter(|mark| !names.iter().any(|name| name == mark))
                .map(str::to_string)
                .collect();
            names.extend(new);
        }
        next += 1;
    }
    false
}

/// The project files that may declare an annotation of that name.
fn annotation_texts(project: &JavaProject, name: &str) -> Vec<String> {
    let ending = format!(".{name}");
    let own = project
        .sources
        .iter()
        .filter(|(class, _)| *class == name || class.ends_with(&ending));
    let texts = own.filter_map(|(_, path)| std::fs::read_to_string(path).ok());
    texts.filter(|text| text.contains("@interface")).collect()
}

fn is_loaded(project: &JavaProject, file: &SourceFile, declaration: Node, settings: &Settings) -> bool {
    annotations(file, declaration)
        .iter()
        .all(|(name, node)| match name.as_str() {
            "Profile" | "Lazy" | "Scope" => false,
            "ConditionalOnProperty" => property_holds(settings, file.text_of(*node)),
            name => !name.starts_with("Conditional") && !hides_a_condition(project, name),
        })
}

/// Whether every profile and every setting of the test loads the class, and the classes around it.
pub fn always_loaded(project: &JavaProject, file: &SourceFile, class: Node, settings: &Settings) -> bool {
    let around = std::iter::successors(Some(class), Up::up);
    around
        .filter(|outer| outer.kind().ends_with("_declaration"))
        .all(|outer| is_loaded(project, file, outer, settings))
}

/// The placeholder `@Value` gives a field: its own, or the one of a constructor parameter that the field only copies.
fn placeholder_of(file: &SourceFile, class: Node, name: &str) -> Option<String> {
    let mut found = None;
    let copied = file.text_of(class).contains(&format!("this.{name} = {name};"));
    walk(class, |node| {
        let own = match node.kind() {
            "field_declaration" => declarators(node).iter().any(|own| is_named(file, *own, name)),
            "formal_parameter" => copied && is_named(file, node, name),
            _ => false,
        };
        if own && let Some(value) = VALUE.captures(file.text_of(node)) {
            found = Some(value[1].to_string());
        }
    });
    found
}

pub fn is_named(file: &SourceFile, declaration: Node, name: &str) -> bool {
    declaration.field("name").is_some_and(|own| file.text_of(own) == name)
}

/// Whether the switch a condition reads is surely on: a field that `@Value` fills with `true`.
fn surely_on(file: &SourceFile, class: Node, condition: Node, settings: &Settings) -> bool {
    let name = file.text_of(condition).trim_start_matches("this.");
    let values = placeholder_of(file, class, name).and_then(|value| settings.resolve(&value));
    values.is_some_and(|values| values.iter().all(|value| value == "true"))
}

fn reads_setting(file: &SourceFile, class: Node, condition: Node) -> bool {
    let mut found = false;
    walk(condition, |node| {
        found |= node.kind() == "identifier" && placeholder_of(file, class, file.text_of(node)).is_some();
    });
    found
}

/// Whether the job's own `if` on a switch may keep it from running in the test.
pub fn may_skip(file: &SourceFile, class: Node, body: Node, settings: &Settings) -> bool {
    let tests = named_children(body)
        .into_iter()
        .filter(|statement| statement.kind() == "if_statement");
    let mut conditions = tests.filter_map(|statement| statement.field("condition"));
    conditions.any(|condition| {
        let inner = named_children(condition).into_iter().next().unwrap_or(condition);
        let negated = inner.kind() == "unary_expression" && file.text_of(inner).starts_with('!');
        let read = inner.field("operand").filter(|_| negated).unwrap_or(inner);
        let switched = SWITCH.is_match(file.text_of(condition)) || reads_setting(file, class, condition);
        switched && !surely_on(file, class, read, settings)
    })
}

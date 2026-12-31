use super::views::{FILLER, SPACE, Views, unescaped, views};
use super::{Names, Suppression};
use regex::{Match, Regex};
use std::collections::HashSet;
use std::sync::LazyLock;

const SPOTBUGS_PACKAGE: &str = r"eduS*\.S*umdS*\.S*csS*\.S*findbugsS*\.S*annotationsS*\.S*";
const PMD_WARNING_NAMES: [&str; 4] = ["all", "unused", "serial", "fallthrough"];
const ERROR_PRONE_ANNOTATIONS: &str = "com.google.errorprone.annotations.";

/// A pattern written for JavaScript, where `S` stands for its `\s` and `\w` and `\b` read ASCII alone.
fn pattern(written: &str) -> Regex {
    let read = written
        .replace("S*", &format!("{SPACE}*"))
        .replace("S+", &format!("{SPACE}+"))
        .replace(r"\w", "[0-9A-Za-z_]")
        .replace(r"\b", r"(?-u:\b)");
    Regex::new(&read).expect("a valid pattern")
}

macro_rules! patterns {
    ($($name:ident = $written:expr;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| pattern($written));)*
    };
}

patterns! {
    SUPPRESS_WARNINGS = r"@S*(?:javaS*\.S*langS*\.S*)?SuppressWarningsS*\(";
    JAVA_LANG_SUPPRESS_WARNINGS = r"@S*javaS*\.S*langS*\.S*SuppressWarningsS*\(";
    SPOTBUGS_IMPORT = r"\bimportS+eduS*\.S*umdS*\.S*csS*\.S*findbugsS*\.S*annotationsS*\.S*(?:SuppressWarnings|\*)S*;";
    JUSTIFICATION = r#"\bjustificationS*=S*"(?:[^"\\]|\\[^\n\r\u{2028}\u{2029}])*""#;
    STRING_LITERAL = r#""((?:[^"\\]|\\[^\n\r\u{2028}\u{2029}])*)""#;
    NESTED_PARENTHESES = r"(\([^()]*)\([^()]*\)";
    ANNOTATION = r"@[\w.]+(?:S*\([^()]*\))?";
    SPACES = r"S+";
    TYPE_KEYWORD = r"\b(?:class|interface|record|enum)\b";
    NULL_UNMARKED = r"@S*(?:\w+S*\.S*)*NullUnmarked\b";
    CAN_IGNORE = r"@S*((?:\w+S*\.S*)*)CanIgnoreReturnValue\b";
    ERROR_PRONE_IMPORT = concat!(r"\bimportS+comS*\.S*googleS*\.S*errorproneS*\.S*annotationsS*\.S*", r"(?:CanIgnoreReturnValue|\*)S*;");
    LITERAL_ARGUMENTS = r#"^(?:S*valueS*=)?(?:S*[{},"])*S*$"#;
}

static SPOTBUGS: LazyLock<Regex> = LazyLock::new(|| pattern(&spotbugs_pattern()));
static SPOTBUGS_AND_BARE: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"{}|@S*SuppressWarnings\b", spotbugs_pattern())));
static PARENTHESIS_AHEAD: LazyLock<Regex> = LazyLock::new(|| pattern(r"^S*\("));

fn spotbugs_pattern() -> String {
    let qualified = r"@S*(?:\w+S*\.S*)*";
    format!(
        r"{qualified}\w*SuppressFBWarnings\b|{qualified}\w+SuppressWarnings\b|@S*{SPOTBUGS_PACKAGE}SuppressWarnings\b"
    )
}

struct Found {
    tool: &'static str,
    offset: usize,
    found: String,
}

struct Values {
    offset: usize,
    after: usize,
    literal: bool,
    values: Vec<String>,
}

fn strings(text: &str) -> impl Iterator<Item = &str> {
    STRING_LITERAL
        .captures_iter(text)
        .map(|found| found.get(1).map_or("", |value| value.as_str()))
}

fn quoted(values: &[&str]) -> String {
    let quoted: Vec<String> = values.iter().map(|value| format!("\"{value}\"")).collect();
    quoted.join(", ")
}

fn warning_values(views: &Views, annotations: &Regex) -> Vec<Values> {
    let code = &views.code;
    annotations
        .find_iter(code)
        .map(|found| {
            let start = found.end();
            let close = code[start..].find(')').map(|at| start + at);
            let last = code.chars().next_back();
            let end = close.unwrap_or_else(|| code.len() - last.map_or(0, char::len_utf8));
            let end = end.max(start);
            let cut_in_half = close.is_none() && last.is_some_and(|character| character.len_utf16() == 2);
            Values {
                offset: found.start(),
                after: close.map_or(0, |at| at + 1),
                literal: !(cut_in_half && start < code.len()) && LITERAL_ARGUMENTS.is_match(&code[start..end]),
                values: strings(&views.without_comments[start..end])
                    .map(str::to_string)
                    .collect(),
            }
        })
        .collect()
}

fn without_nested_parentheses(text: &str) -> String {
    let mut current = text.to_string();
    loop {
        let next = NESTED_PARENTHESES.replace_all(&current, "$1").into_owned();
        if next == current {
            return current;
        }
        current = next;
    }
}

fn declaration_after(code: &str, offset: usize) -> String {
    let rest = &code[offset..];
    let rest = rest.find(['{', ';']).map_or(rest, |end| &rest[..end]);
    let flat = without_nested_parentheses(rest);
    let bare = ANNOTATION.replace_all(&flat, " ");
    SPACES.replace_all(&bare, " ").trim_matches(' ').to_string()
}

fn is_method_declaration(declaration: &str) -> bool {
    declaration.find('(').is_some_and(|open| {
        let head = &declaration[..open];
        !head.contains('=') && !TYPE_KEYWORD.is_match(head)
    })
}

fn pmd(views: &Views, values: &[Values], accepted_markers: &HashSet<String>) -> Vec<Found> {
    let mut all = Vec::new();
    for annotation in values {
        if !annotation.literal {
            all.push(Found {
                tool: "pmd",
                offset: annotation.offset,
                found: "a constant expression".to_string(),
            });
            continue;
        }
        let silences: Vec<&str> = annotation
            .values
            .iter()
            .map(String::as_str)
            .filter(|value| PMD_WARNING_NAMES.contains(value) || *value == "PMD" || value.starts_with("PMD."))
            .collect();
        let accepted = silences.iter().all(|value| accepted_markers.contains(*value))
            && is_method_declaration(&declaration_after(&views.code, annotation.after));
        if !silences.is_empty() && !accepted {
            all.push(Found {
                tool: "pmd",
                offset: annotation.offset,
                found: quoted(&silences),
            });
        }
    }
    all
}

fn silences_error_prone(value: &str, suppressible: &HashSet<String>) -> bool {
    (suppressible.contains(value) && !PMD_WARNING_NAMES.contains(&value))
        || value == "NullAway"
        || value.starts_with("NullAway.")
}

fn error_prone(views: &Views, values: &[Values], suppressible: &HashSet<String>) -> Vec<Found> {
    let found = |offset: usize, found: String| Found {
        tool: "errorprone",
        offset,
        found,
    };
    let mut all: Vec<Found> = values
        .iter()
        .filter_map(|annotation| {
            let silenced: Vec<&str> = annotation
                .values
                .iter()
                .map(String::as_str)
                .filter(|value| silences_error_prone(value, suppressible))
                .collect();
            (!silenced.is_empty()).then(|| found(annotation.offset, quoted(&silenced)))
        })
        .collect();
    let code = &views.code;
    all.extend(
        NULL_UNMARKED
            .find_iter(code)
            .map(|at| found(at.start(), "@NullUnmarked".to_string())),
    );
    let imported = ERROR_PRONE_IMPORT.is_match(code);
    all.extend(CAN_IGNORE.captures_iter(code).filter_map(|annotation| {
        let qualifier = SPACES.replace_all(&annotation[1], "");
        let of_the_project = if qualifier.is_empty() {
            !imported
        } else {
            qualifier != ERROR_PRONE_ANNOTATIONS
        };
        let at = annotation.get(0).map_or(0, |whole| whole.start());
        of_the_project.then(|| found(at, "@CanIgnoreReturnValue declared by the project".to_string()))
    }));
    all
}

fn annotation_end(code: &str, found: Match) -> usize {
    let after = found.end();
    if PARENTHESIS_AHEAD.is_match(&code[after..]) {
        code[after..].find(')').map_or(0, |at| after + at + 1)
    } else {
        after
    }
}

fn spotbugs_found(annotation: &str) -> String {
    let bare = JUSTIFICATION.replace_all(annotation, "");
    let values: Vec<&str> = strings(&bare).collect();
    if values.is_empty() {
        "a suppression of every bug pattern".to_string()
    } else {
        quoted(&values)
    }
}

fn spotbugs(views: &Views, include_suppress_warnings: bool) -> Vec<Found> {
    let annotations = if include_suppress_warnings {
        &SPOTBUGS_AND_BARE
    } else {
        &SPOTBUGS
    };
    annotations
        .find_iter(&views.code)
        .map(|found| {
            let start = found.start();
            let end = annotation_end(&views.code, found).max(start);
            Found {
                tool: "spotbugs",
                offset: start,
                found: spotbugs_found(&views.without_comments[start..end]),
            }
        })
        .collect()
}

fn is_trimmed_by_javascript(character: char) -> bool {
    (character.is_whitespace() && character != '\u{85}') || character == '\u{feff}' || character == FILLER
}

fn line_text(code: &str, offset: usize) -> &str {
    let start = code[..offset].rfind('\n').map_or(0, |at| at + 1);
    let end = code[offset..].find('\n').map_or(code.len(), |at| offset + at);
    code[start..end].trim_matches(is_trimmed_by_javascript)
}

pub fn suppressions(source: &str, names: &Names) -> Vec<Suppression> {
    if !source.contains('@') && !source.contains("\\u") {
        return Vec::new();
    }
    let views = views(&unescaped(source));
    let code = &views.code;
    let spotbugs_owns = SPOTBUGS_IMPORT.is_match(code);
    let annotations = if spotbugs_owns {
        &JAVA_LANG_SUPPRESS_WARNINGS
    } else {
        &SUPPRESS_WARNINGS
    };
    let values = warning_values(&views, annotations);
    let mut all = pmd(&views, &values, &names.accepted);
    all.extend(error_prone(&views, &values, &names.suppressible));
    all.extend(spotbugs(&views, spotbugs_owns));
    all.sort_by_key(|found| found.offset);
    let clean = |text: &str| text.replace(FILLER, "");
    let mut counted = (0, 1);
    all.into_iter()
        .map(|Found { tool, offset, found }| {
            let found = clean(&found);
            let key = format!(
                "{found}\0{}\0{}",
                clean(&declaration_after(code, offset)),
                clean(line_text(code, offset))
            );
            counted.1 += code[counted.0..offset].matches('\n').count();
            counted.0 = offset;
            Suppression {
                tool,
                line: counted.1,
                found,
                key,
            }
        })
        .collect()
}

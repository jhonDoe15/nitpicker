//! The names `UnnecessaryImport` counts as used in documentation comments: `@see`, `{@link}`, `{@value}`,
//! `@throws`, `@exception`, snippet links and Markdown references.
use super::unnecessary::State;
use crate::java::pmd::coded::comments::{Comment, Comments, without_markup};
use crate::java::pmd::coded::ctx::Ctx;
use regex::{Captures, Regex};
use std::sync::LazyLock;

const ALPHA: &str = "[A-Za-z]";
const WORD: &str = "[A-Za-z0-9_]";
const SPACE: &str = "[ \\t\\n\\x0B\\x0C\\r]";
const ANY: &str = "[^\\n\\r\\x{85}\\x{2028}\\x{2029}]";

fn type_part() -> String {
    format!(
        "((?:{ALPHA}{WORD}*\\.)*(?:{ALPHA}{WORD}*))?(?:#{WORD}*(?:\\(([.A-Za-z0-9_ \\t\\n\\x0B\\x0C\\r,\\[\\]]*)\\))?)?"
    )
}

static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let part = type_part();
    [
        format!("@see{SPACE}+{part}"),
        format!("\\{{@link(?:plain)?{SPACE}+{part}[ \\t\\n\\x0B\\x0C\\r\\}}]"),
        format!("\\{{@value{SPACE}+({ALPHA}{WORD}*)[ \\t\\n\\x0B\\x0C\\r#\\}}]"),
        format!("@throws{SPACE}+({ALPHA}{WORD}*)"),
        format!("@exception{SPACE}+({ALPHA}{WORD}*)"),
        format!("//{SPACE}*@link{SPACE}+(?:{ANY}*?)?target=[\"']?{part}[\"']?"),
        format!("\\[{part}]"),
    ]
    .iter()
    .map(|pattern| Regex::new(pattern).expect("javadoc pattern"))
    .collect()
});

static PARAMETER_SPLIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("[ \\t\\n\\x0B\\x0C\\r]*,[ \\t\\n\\x0B\\x0C\\r]*").expect("split"));

fn lines(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
        found.push(&rest[..end]);
        let skip = if rest[end..].starts_with("\r\n") {
            2
        } else {
            usize::from(end < rest.len())
        };
        rest = &rest[end + skip..];
    }
    found
}

/// Marks the imports that documentation comments name as used. False when PMD would fail on the file: a name
/// it cannot read as a class name.
pub fn references(ctx: &Ctx, state: &mut State) -> bool {
    let documentation = Comments::of(ctx.file)
        .grouped
        .into_iter()
        .filter(Comment::is_documentation);
    for comment in documentation {
        let filtered: Vec<&str> = lines(&comment.text).into_iter().map(without_markup).collect();
        let text = filtered.join("\n");
        for found in PATTERNS.iter().flat_map(|pattern| pattern.captures_iter(&text)) {
            if !reference_names(&found).all(|name| named(ctx, state, name)) {
                return false;
            }
            if state.singles.is_empty() {
                return true;
            }
        }
    }
    true
}

/// The class a reference names, then the types of the parameters written behind it.
fn reference_names<'t>(found: &Captures<'t>) -> impl Iterator<Item = &'t str> {
    let parameters = found
        .get(2)
        .map(|parameters| PARAMETER_SPLIT.split(parameters.as_str()));
    let class = found.get(1).map(|name| name.as_str());
    class.into_iter().chain(parameters.into_iter().flatten())
}

fn named(ctx: &Ctx, state: &mut State, reference: &str) -> bool {
    let first = reference.split('.').next().unwrap_or(reference);
    state.singles.retain(|entry| entry.simple() != first);
    if reference.is_empty() {
        return true;
    }
    let index = ctx.machine.resolver.index;
    let compact: String = reference.chars().filter(|c| !c.is_whitespace()).collect();
    if !state.wide_types.is_empty() {
        let Some(class) = class_part(&compact) else {
            return false;
        };
        state
            .wide_types
            .retain(|entry| !index.has(&format!("{}.{class}", entry.name)));
    }
    state
        .wide_static
        .retain(|entry| !(index.has(&entry.name) && index.has(&format!("{}.{reference}", entry.name))));
    true
}

/// The class name of a possibly array type name; nothing when PMD rejects it as a class name.
fn class_part(name: &str) -> Option<&str> {
    let mut end = name.len();
    while end >= 2 && name[..end].ends_with("[]") {
        end -= 2;
    }
    let class = &name[..end];
    let mut chars = class.chars();
    let first = chars.next()?;
    let valid = (first.is_alphabetic() || first == '_' || first == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '.');
    valid.then_some(class)
}

//! The names `UnnecessaryImport` counts as used in documentation comments: `@see`, `{@link}`, `{@value}`,
//! `@throws`, `@exception`, snippet links and Markdown references.
use super::unnecessary::State;
use crate::engine::source::SourceFile;
use crate::java::pmd::coded::ctx::Ctx;
use regex::Regex;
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

/// PMD's `removeCommentMarkup` for one line.
fn without_markup(line: &str) -> &str {
    let line = line.trim_matches(|c: char| c <= ' ');
    let line = line.strip_suffix("*/").unwrap_or(line);
    let from = if line.starts_with("/**") || line.starts_with("///") {
        3
    } else if line.starts_with("//") || line.starts_with("/*") {
        2
    } else if line.starts_with('*') {
        1
    } else {
        0
    };
    line[from..].trim_matches(|c: char| c <= ' ')
}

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

/// The documentation comments of a file, as PMD groups them: each `/** */` comment, and each run of `///` lines
/// on consecutive lines.
fn doc_comments(file: &SourceFile) -> Vec<String> {
    let mut comments = Vec::new();
    let mut markdown: Option<(String, usize)> = None;
    let mut cursor = file.tree.root_node().walk();
    let mut stack = vec![file.tree.root_node()];
    let mut all = Vec::new();
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "line_comment" | "block_comment") {
            all.push(node);
            continue;
        }
        let kids: Vec<_> = node.children(&mut cursor).collect();
        stack.extend(kids.into_iter().rev());
    }
    all.sort_by_key(|node| node.start_byte());
    for node in all {
        let text = file.text_of(node);
        let line = node.start_position().row;
        if text.starts_with("///") {
            let line_text = format!("{text}\n");
            match &mut markdown {
                Some((block, last)) if line - *last <= 1 => {
                    block.push_str(&line_text);
                    *last = line;
                }
                _ => {
                    comments.extend(markdown.take().map(|(block, _)| block));
                    markdown = Some((line_text, line));
                }
            }
            continue;
        }
        comments.extend(markdown.take().map(|(block, _)| block));
        if text.starts_with("/**") && !text.starts_with("/**/") {
            comments.push(text.to_string());
        }
    }
    comments.extend(markdown.map(|(block, _)| block));
    comments
}

/// Marks the imports that documentation comments name as used. False when PMD would fail on the file: a name
/// it cannot read as a class name.
pub fn references(ctx: &Ctx, state: &mut State) -> bool {
    for comment in doc_comments(ctx.file) {
        let filtered: Vec<&str> = lines(&comment).into_iter().map(without_markup).collect();
        let text = filtered.join("\n");
        for pattern in PATTERNS.iter() {
            for found in pattern.captures_iter(&text) {
                if let Some(name) = found.get(1) {
                    if !named(ctx, state, name.as_str()) {
                        return false;
                    }
                }
                if let Some(parameters) = found.get(2).filter(|_| pattern.captures_len() > 2) {
                    for parameter in PARAMETER_SPLIT.split(parameters.as_str()) {
                        if !named(ctx, state, parameter) {
                            return false;
                        }
                    }
                }
                if state.singles.is_empty() {
                    return true;
                }
            }
        }
    }
    true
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

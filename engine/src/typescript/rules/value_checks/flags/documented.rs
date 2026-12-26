//! The parameters a documentation comment calls booleans: `@param {boolean} name`, with the `jsdoc` option.
use crate::typescript::ParsedFile;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

static BOOLEAN_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"@param[\s\x{FEFF}]+\{[\s\x{FEFF}]*boolean[\s\x{FEFF}]*\}[\s\x{FEFF}]+(?:\[[\s\x{FEFF}]*)?([0-9A-Za-z_$]+)",
    )
    .expect("pattern")
});

/// The names tagged in the documentation comments right before `anchor`.
pub fn boolean_parameters(file: &ParsedFile, anchor: Node) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = anchor.start();
    for comment in file
        .program
        .comments
        .iter()
        .rev()
        .filter(|comment| comment.span.end <= anchor.start())
    {
        if !file.slice(comment.span.end, at).trim().is_empty() {
            break;
        }
        at = comment.span.start;
        let text = file.slice(comment.span.start, comment.span.end);
        if text.starts_with("/**") {
            found.extend(BOOLEAN_TAG.captures_iter(text).map(|tag| tag[1].to_string()));
        }
    }
    found
}

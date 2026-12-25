//! What makes javac take a declaration of a source file as deprecated: `@Deprecated`, with `forRemoval = true` for a
//! removal, or a `@deprecated` tag at the start of a line of the Javadoc comment right before the declaration.
use super::model::{DEPRECATED_BY_TAG, DEPRECATED_FOR_REMOVAL};
use crate::engine::source::{SourceFile, children};
use crate::java::helpers::modifiers;
use tree_sitter::Node;

/// The names that stand in a declaration's annotations for its deprecation beyond the `DEPRECATED` flag.
pub fn marks(file: &SourceFile, declaration: Node) -> Vec<String> {
    let mut found = Vec::new();
    if for_removal(file, declaration) {
        found.push(DEPRECATED_FOR_REMOVAL.to_string());
    }
    if annotation(file, declaration).is_none() && tagged(file, declaration) {
        found.push(DEPRECATED_BY_TAG.to_string());
    }
    found
}

/// Whether javac takes the declaration as deprecated.
pub fn deprecated(file: &SourceFile, declaration: Node) -> bool {
    annotation(file, declaration).is_some() || tagged(file, declaration)
}

/// Whether the declaration carries `@Deprecated`.
pub fn annotated(file: &SourceFile, declaration: Node) -> bool {
    annotation(file, declaration).is_some()
}

fn annotation<'t>(file: &SourceFile, declaration: Node<'t>) -> Option<Node<'t>> {
    let holder = modifiers(declaration)?;
    children(holder).into_iter().find(|part| {
        matches!(part.kind(), "marker_annotation" | "annotation")
            && part
                .child_by_field_name("name")
                .is_some_and(|name| matches!(file.text_of(name), "Deprecated" | "java.lang.Deprecated"))
    })
}

fn for_removal(file: &SourceFile, declaration: Node) -> bool {
    let Some(arguments) = annotation(file, declaration).and_then(|found| found.child_by_field_name("arguments")) else {
        return false;
    };
    children(arguments).into_iter().any(|pair| {
        pair.kind() == "element_value_pair"
            && pair
                .child_by_field_name("key")
                .is_some_and(|key| file.text_of(key) == "forRemoval")
            && pair
                .child_by_field_name("value")
                .is_some_and(|value| file.text_of(value) == "true")
    })
}

/// Whether a Javadoc comment before the declaration has a `@deprecated` tag: javac's token keeps the flag of any
/// `/**` comment among the comments right before its first token, not only the nearest.
pub fn tagged(file: &SourceFile, declaration: Node) -> bool {
    let mut current = declaration.prev_sibling();
    while let Some(comment) = current.filter(|node| node.kind().ends_with("comment")) {
        let text = file.text_of(comment);
        if comment.kind() == "block_comment" && text.starts_with("/**") && text != "/**/" && has_tag(text) {
            return true;
        }
        current = comment.prev_sibling();
    }
    false
}

/// javac's scan of a doc comment: after the spaces and stars that start a line, `@deprecated` followed by a space or
/// by the end of the comment.
fn has_tag(text: &str) -> bool {
    let body = &text[3..text.len().saturating_sub(2).max(3)];
    let ended = |rest: &str| rest.is_empty() || rest.starts_with(char::is_whitespace);
    body.split(['\n', '\r']).any(|line| {
        let line = line
            .trim_start_matches([' ', '\t', '\u{c}'])
            .trim_start_matches('*')
            .trim_start_matches([' ', '\t', '\u{c}']);
        line.strip_prefix("@deprecated").is_some_and(ended)
    })
}

#[cfg(test)]
mod tests {
    use super::has_tag;

    #[test]
    fn reads_the_tag_at_the_start_of_a_line() {
        assert!(has_tag("/** @deprecated */"));
        assert!(has_tag("/**@deprecated*/"));
        assert!(has_tag("/**\n * Old.\n * @deprecated use spin\n */"));
        assert!(!has_tag("/** text @deprecated inline */"));
        assert!(!has_tag("/**\n * @deprecatedNot really\n */"));
    }
}

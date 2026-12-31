use crate::java::checkstyle::javadoc::JNode;
use crate::java::checkstyle::report::Report;

const SOURCE: &str = "com.puppycrawl.tools.checkstyle.checks.javadoc.JavadocTagContinuationIndentationCheck";
const MESSAGE: &str = "Line continuation have incorrect indentation level, expected level should be 4.";
const PREFORMATTED: &str = "pre";
const INDENT: usize = 5;

/// JavadocTagContinuationIndentation: the further lines of a block tag's description are indented by four more
/// blanks than its first line. Only lines that start with an asterisk count. So do the lines of the element of
/// `@see <a>`.
pub fn check(docs: &[(usize, JNode)], report: &mut Report) {
    for (_, root) in docs {
        root.visit(&mut |node| {
            if node.kind.ends_with("_BLOCK_TAG") {
                lines(node, report);
            }
        });
    }
}

fn lines(tag: &JNode, report: &mut Report) {
    if let Some(element) = tag.first("HTML_ELEMENT") {
        let mut parts = Vec::new();
        parts_of(element, &mut parts);
        part_lines(&parts, 0, report);
    }
    let Some(place) = tag.children.iter().position(|child| child.kind == "DESCRIPTION") else {
        return;
    };
    let is_break = |node: &&JNode| matches!(node.kind, "NEWLINE" | "LEADING_ASTERISK") || is_blank_text(node);
    let breaks = tag.children[..place].iter().rev().take_while(is_break).count();
    let mut parts: Vec<&JNode> = tag.children[place - breaks..place].iter().collect();
    parts_of(&tag.children[place], &mut parts);
    part_lines(&parts, breaks, report);
}

/// The first parts, as many as `breaks`, are the line breaks before the description.
fn part_lines(parts: &[&JNode], breaks: usize, report: &mut Report) {
    for (index, _) in parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.kind == "LEADING_ASTERISK")
    {
        let Some(first) = parts
            .get(index + 1)
            .filter(|first| matches!(first.kind, "TEXT" | "ATTRIBUTE_VALUE"))
        else {
            continue;
        };
        let second = parts.get(index + 2);
        if is_blank_text(first) && second.is_none_or(|second| second.kind == "NEWLINE") {
            continue;
        }
        let blanks = first.text.len() - first.text.trim_start().len();
        let after = if index < breaks { parts.get(breaks) } else { second };
        if blanks < INDENT && !after.is_some_and(|after| is_preformatted(after)) {
            report.at(first.line, None, SOURCE, MESSAGE.to_string());
        }
    }
}

/// The parts of a description in order. An inline tag, an HTML element without an end tag, an HTML comment and
/// a `<pre>` element are one part each.
fn parts_of<'n>(node: &'n JNode, parts: &mut Vec<&'n JNode>) {
    let is_whole = matches!(node.kind, "JAVADOC_INLINE_TAG" | "VOID_ELEMENT" | "HTML_COMMENT");
    if is_whole || node.children.is_empty() || is_preformatted(node) {
        parts.push(node);
        return;
    }
    for child in &node.children {
        parts_of(child, parts);
    }
}

fn is_preformatted(node: &JNode) -> bool {
    node.first("HTML_TAG_START")
        .and_then(|tag| tag.first("TAG_NAME"))
        .is_some_and(|name| name.text.eq_ignore_ascii_case(PREFORMATTED))
}

fn is_blank_text(node: &JNode) -> bool {
    node.kind == "TEXT" && node.text.trim().is_empty()
}

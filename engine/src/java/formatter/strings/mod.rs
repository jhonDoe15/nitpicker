//! String literals that are too long for their line, and text blocks.
mod blocks;
mod long;
mod place;

use super::Options;
use super::input::{Input, newlines};
use super::syntax::{self, Node, NodeKind, flattened};
use long::Long;
use place::Lines;

const DELIMITER: &str = "\"\"\"";

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Replacement {
    start: usize,
    end: usize,
    text: String,
}

fn is_string(input: &Input, node: &Node) -> bool {
    matches!(node.kind, NodeKind::Literal) && input.text[node.start..].starts_with('"')
}

/// Whether a place is in a label of a case whose body is one block. palantir-java-format lays out only what changed, which
/// then ends within the line of the block.
fn is_label_of_block(node: &Node, place: usize) -> bool {
    let NodeKind::Switch(_, cases) = &node.kind else {
        return false;
    };
    cases.iter().any(|case| {
        matches!(&case.body[..], [body] if !case.is_rule
            && matches!(body.kind, NodeKind::Block { .. })
            && (case.start..body.start).contains(&place))
    })
}

/// What is written again, in the order of the text; nothing when two of them overlap.
fn replacements(text: &str, options: Options) -> Option<Vec<Replacement>> {
    let input = Input::new(text)?;
    let tree = syntax::parse(&input)?;
    let nodes = flattened(&tree);
    let separator = newlines::guess_separator(text);
    let mut found = Vec::new();
    for (at, (node, _)) in nodes
        .iter()
        .enumerate()
        .filter(|(_, (node, _))| is_string(&input, node))
    {
        if text[node.start..].starts_with(DELIMITER) {
            found.push(if options.is_palantir {
                let lines = Lines {
                    input: &input,
                    nodes: &nodes,
                };
                blocks::moved(text, node, separator, lines.block_indent(at))?
            } else {
                blocks::indented(text, node, separator)?
            });
        } else {
            let long = Long {
                input: &input,
                nodes: &nodes,
                separator,
                width: options.width,
                is_palantir: options.is_palantir,
            };
            found.extend(long.wrapped(at)?);
        }
    }
    let is_label = |place: usize| nodes.iter().any(|(node, _)| is_label_of_block(node, place));
    if options.is_palantir && found.iter().any(|replacement| is_label(replacement.start)) {
        return None;
    }
    found.sort_unstable();
    found.dedup();
    found
        .is_sorted_by(|before, next| before.end <= next.start)
        .then_some(found)
}

/// Whether some line is too long, its line break included, or may have a text block.
pub fn is_needed(text: &str, width: usize) -> bool {
    newlines::lines(text)
        .iter()
        .any(|line| newlines::width(line) > width || line.contains(DELIMITER))
}

/// The laid out text with its strings written again; nothing when laying it out once more would change it.
pub fn reflowed(text: &str, options: Options) -> Option<String> {
    let replacements = replacements(text, options)?;
    if replacements.is_empty() {
        return Some(text.to_string());
    }
    if super::laid_out(text, options)? != text {
        return None;
    }
    let found = applied(text, replacements);
    if !options.is_palantir {
        return Some(found);
    }
    let again = super::laid_out(&found, options)?;
    if again == found {
        return Some(found);
    }
    let replacements = self::replacements(&again, options)?;
    Some(applied(&again, replacements))
}

fn applied(text: &str, replacements: Vec<Replacement>) -> String {
    let mut found = String::new();
    let mut taken = 0;
    for replacement in replacements {
        found.push_str(&text[taken..replacement.start]);
        found.push_str(&replacement.text);
        taken = replacement.end;
    }
    found.push_str(&text[taken..]);
    found
}

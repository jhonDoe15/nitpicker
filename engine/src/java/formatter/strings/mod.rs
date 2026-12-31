//! String literals that are too long for their line, and text blocks.
mod blocks;
mod long;

use super::Options;
use super::input::{Input, newlines};
use super::syntax::{self, Node, NodeKind, flattened};
use long::Long;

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
            found.push(blocks::indented(text, node, separator)?);
        } else {
            let long = Long {
                input: &input,
                nodes: &nodes,
                separator,
                width: options.width,
            };
            found.extend(long.wrapped(at)?);
        }
    }
    found.sort_unstable();
    found.dedup();
    found
        .is_sorted_by(|before, next| before.end <= next.start)
        .then_some(found)
}

/// Whether some line is too long or may have a text block.
pub fn is_needed(text: &str, width: usize) -> bool {
    newlines::lines(text)
        .iter()
        .any(|line| newlines::width(line.trim_end_matches(['\r', '\n'])) > width || line.contains(DELIMITER))
}

/// The laid out text with its strings written again; nothing when laying it out once more would change it.
pub fn reflowed(text: &str, options: Options) -> Option<String> {
    let replacements = replacements(text, options)?;
    if !replacements.is_empty() && super::laid_out(text, options)? != text {
        return None;
    }
    let mut found = String::new();
    let mut taken = 0;
    for replacement in replacements {
        found.push_str(&text[taken..replacement.start]);
        found.push_str(&replacement.text);
        taken = replacement.end;
    }
    found.push_str(&text[taken..]);
    Some(found)
}

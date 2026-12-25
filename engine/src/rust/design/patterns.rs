//! The variant paths an or-pattern lists, when nothing in it looks into a variant.
use crate::engine::source::{named_children, walk};
use tree_sitter::{Node, Parser};

/// What may stand inside a variant's parentheses or braces and still take every value of it.
const OPEN: &[&str] = &[
    "identifier",
    "mut_pattern",
    "ref_pattern",
    "mutable_specifier",
    "remaining_field_pattern",
    "field_pattern",
    "shorthand_field_identifier",
    "field_identifier",
];

/// The variant paths of `pattern`, one per alternative; `None` when an alternative is not a whole variant.
pub fn alternatives(text: &str, pattern: Node) -> Option<Vec<String>> {
    if pattern.kind() == "or_pattern" {
        let mut found = Vec::new();
        for part in named_children(pattern) {
            found.extend(alternatives(text, part)?);
        }
        return Some(found);
    }
    let path = match pattern.kind() {
        "scoped_identifier" => pattern,
        "tuple_struct_pattern" | "struct_pattern" => pattern.child_by_field_name("type")?,
        _ => return None,
    };
    let mut whole = true;
    for inside in named_children(pattern)
        .into_iter()
        .filter(|inside| *inside != path && pattern.kind() != "scoped_identifier")
    {
        walk(inside, |node| {
            let kind = node.kind();
            let constant =
                kind == "identifier" && text[node.byte_range()].starts_with(|first: char| first.is_uppercase());
            whole &= !node.is_named() || (OPEN.contains(&kind) && !constant);
        });
    }
    whole.then(|| vec![text[path.byte_range()].split_whitespace().collect()])
}

/// The alternatives of `matches!(value, pattern)`, from the text of its parentheses; a guard gives `None`.
pub fn of_matches(tokens: &str) -> Option<Vec<String>> {
    let inside = tokens.get(1..tokens.len().checked_sub(1)?)?;
    let pattern = inside.get(comma(inside)? + 1..)?.trim().trim_end_matches(',');
    let text = format!("fn f() {{ match x {{ {pattern} => 0 }} }}");
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).ok()?;
    let tree = parser.parse(&text, None)?;
    if tree.root_node().has_error() {
        return None;
    }
    let mut found = None;
    walk(tree.root_node(), |node| {
        if node.kind() == "match_pattern" && found.is_none() && node.child_by_field_name("condition").is_none() {
            found = named_children(node)
                .into_iter()
                .next()
                .and_then(|pattern| alternatives(&text, pattern));
        }
    });
    found
}

/// Where the first comma outside every bracket is.
fn comma(text: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (at, letter) in text.char_indices() {
        match letter {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => return Some(at),
            _ => {}
        }
    }
    None
}

/// Whether the value of an arm is just `true` or `false`, however it is wrapped.
pub fn is_yes_or_no(value: Node) -> bool {
    let mut inside = value;
    while matches!(
        inside.kind(),
        "block" | "expression_statement" | "parenthesized_expression" | "return_expression"
    ) {
        let held: Vec<Node> = named_children(inside)
            .into_iter()
            .filter(|child| !child.kind().ends_with("comment"))
            .collect();
        let [only] = held[..] else { return false };
        inside = only;
    }
    inside.kind() == "boolean_literal"
}

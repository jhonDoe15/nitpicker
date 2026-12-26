use crate::engine::source::{SourceFile, unparenthesized};
use crate::rust::typed::{Values, first};
use tree_sitter::Node;

pub struct Step<'t> {
    pub node: Node<'t>,
    pub written: String,
    pub called: bool,
}

pub struct Path<'t> {
    pub steps: Vec<Step<'t>>,
}

pub struct Operand<'t> {
    pub path: Path<'t>,
    pub negated: bool,
    pub constant: Option<String>,
}

const LITERALS: &[&str] = &[
    "integer_literal",
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "boolean_literal",
    "negative_literal",
];

pub fn operator<'s>(file: &'s SourceFile, node: Node) -> Option<&'s str> {
    node.child_by_field_name("operator").map(|held| file.text_of(held))
}

fn bare(file: &SourceFile, node: Node) -> bool {
    let arguments = node.child_by_field_name("arguments");
    arguments.is_some_and(|held| first(held).is_none()) && !file.text_of(node).contains("::<")
}

pub fn path<'t>(file: &SourceFile, node: Node<'t>) -> Option<Path<'t>> {
    let mut steps = Vec::new();
    let mut at = unparenthesized(node);
    loop {
        let (field, called) = match at.kind() {
            "identifier" | "self" => {
                steps.push(Step {
                    node: at,
                    written: file.text_of(at).to_string(),
                    called: false,
                });
                steps.reverse();
                return (steps.len() > 1).then_some(Path { steps });
            }
            "field_expression" => (at, false),
            "call_expression" if bare(file, at) => (at.child_by_field_name("function")?, true),
            _ => return None,
        };
        let name = (field.kind() == "field_expression")
            .then(|| field.child_by_field_name("field"))
            .flatten()?;
        let name = file.text_of(name);
        let written = if called { format!("{name}()") } else { name.to_string() };
        steps.push(Step {
            node: at,
            written,
            called,
        });
        at = unparenthesized(field.child_by_field_name("value")?);
    }
}

fn negation<'t>(file: &SourceFile, node: Node<'t>) -> Option<Node<'t>> {
    (node.kind() == "unary_expression" && file.text_of(node).starts_with('!'))
        .then(|| first(node))
        .flatten()
}

fn constant<'t>(values: &Values<'_, 't>, node: Node<'t>) -> Option<String> {
    match unparenthesized(node) {
        literal if LITERALS.contains(&literal.kind()) => Some(values.file.text_of(literal).to_string()),
        named if matches!(named.kind(), "identifier" | "scoped_identifier") => {
            values.path(named).filter(|path| !values.project.ambiguous(path))
        }
        _ => None,
    }
}

pub fn operand<'t>(values: &Values<'_, 't>, node: Node<'t>) -> Option<Operand<'t>> {
    let file = values.file;
    let mut node = unparenthesized(node);
    let mut negated = false;
    while let Some(inner) = negation(file, node) {
        node = unparenthesized(inner);
        negated = !negated;
    }
    if node.kind() != "binary_expression" {
        return Some(Operand {
            path: path(file, node)?,
            negated,
            constant: None,
        });
    }
    let unequal = match operator(file, node)? {
        "==" => false,
        "!=" => true,
        _ => return None,
    };
    let (left, right) = (node.child_by_field_name("left")?, node.child_by_field_name("right")?);
    let (read, constant) = match constant(values, right) {
        Some(constant) => (left, constant),
        None => (right, constant(values, left)?),
    };
    Some(Operand {
        path: path(file, read)?,
        negated: negated != unequal,
        constant: Some(constant),
    })
}

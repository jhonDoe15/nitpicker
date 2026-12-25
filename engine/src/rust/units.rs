//! Rust functions as units for the shared near-duplicate rules: tree-sitter-rust's kinds in the shared walker's
//! table, and hooks for the kinds a table cannot describe (unary, reference, `?` and `.await` operators, closures,
//! ranges, `let`, `if`, loops, `match`, `break` and `continue`, blocks).
//! A name is `bound` when the function declares it (parameters, `let`, loop and closure patterns, match arms) and
//! `free` otherwise.
use super::standing::{Reader, places_any, rendered};
use super::structure;
use crate::engine::source::{SourceFile, children, named_children};
use crate::near::units::{
    Functions, Grammar, Hooks, Kinds, Part, SNIPPET_LENGTH, Shape, TreeNode, Unit, Value, Walker, none,
};
use tree_sitter::Node;

pub const GRAMMAR: Grammar = Grammar {
    functions: Functions {
        kinds: &["function_item"],
        name: "name",
        parameters: "parameters",
        result: "return_type",
        body: "body",
        modifiers: Some("function_modifiers"),
    },
    skipped: &[
        "line_comment",
        "block_comment",
        "attribute_item",
        "inner_attribute_item",
    ],
    wildcard: Some("_"),
    expressions: &[
        ("identifier", Shape::Name),
        ("scoped_identifier", Shape::FreeName),
        ("self", Shape::This),
        ("integer_literal", Shape::Literal("number")),
        ("float_literal", Shape::Literal("number")),
        ("string_literal", Shape::Literal("string")),
        ("raw_string_literal", Shape::Literal("string")),
        ("char_literal", Shape::Literal("string")),
        ("boolean_literal", Shape::Literal("boolean")),
        ("parenthesized_expression", Shape::Inner),
        (
            "binary_expression",
            Shape::Node {
                kind: "binary",
                value: Value::Operator("operator"),
                parts: &[Part::Field("left"), Part::Field("right")],
                snippet: true,
            },
        ),
        (
            "assignment_expression",
            Shape::Node {
                kind: "assign",
                value: Value::Fixed("="),
                parts: &[Part::Field("left"), Part::Field("right")],
                snippet: true,
            },
        ),
        (
            "compound_assignment_expr",
            Shape::Node {
                kind: "assign",
                value: Value::Operator("operator"),
                parts: &[Part::Field("left"), Part::Field("right")],
                snippet: true,
            },
        ),
        (
            "call_expression",
            Shape::Node {
                kind: "call",
                value: Value::None,
                parts: &[Part::Field("function"), Part::Each("arguments")],
                snippet: true,
            },
        ),
        (
            "field_expression",
            Shape::Node {
                kind: "member",
                value: Value::Text("field"),
                parts: &[Part::Field("value")],
                snippet: true,
            },
        ),
        (
            "index_expression",
            Shape::Node {
                kind: "index",
                value: Value::None,
                parts: &[Part::Child(0), Part::Child(1)],
                snippet: true,
            },
        ),
        ("type_identifier", Shape::Type),
        ("macro_invocation", Shape::Opaque),
        ("if_expression", Shape::Opaque),
        ("match_expression", Shape::Opaque),
        ("loop_expression", Shape::Opaque),
        ("block", Shape::Opaque),
        ("unsafe_block", Shape::Opaque),
        ("async_block", Shape::Opaque),
    ],
    types: Kinds {
        exact: &[],
        suffixes: &["_type"],
    },
    statements: &[(
        "return_expression",
        Shape::Node {
            kind: "return",
            value: Value::None,
            parts: &[Part::Child(0)],
            snippet: false,
        },
    )],
    wrappers: &["expression_statement"],
    ignored: &["empty_statement"],
    opaque_statements: Kinds {
        exact: &["macro_definition"],
        suffixes: &["_item"],
    },
    no_value: &[
        "let_declaration",
        "if_expression",
        "match_expression",
        "for_expression",
        "while_expression",
        "loop_expression",
        "return_expression",
        "break_expression",
        "continue_expression",
    ],
    parameter_type: "type",
    parameters: &[("parameter", Part::Field("pattern")), ("self_parameter", Part::This)],
    declares: &[
        ("let_declaration", "pattern"),
        ("parameter", "pattern"),
        ("for_expression", "pattern"),
        ("let_condition", "pattern"),
        ("match_pattern", ""),
        ("closure_parameters", ""),
    ],
    pattern_reads: &["type", "condition"],
    upper_case_constants: true,
    identifier: "identifier",
    quotes: &['"', '\'', '`'],
    snippet: SNIPPET_LENGTH,
};

/// The functions of one file, named as the structure facts name them.
struct RustHooks<'r> {
    names: Vec<structure::Function>,
    reader: Option<&'r Reader<'r>>,
}

/// The branch of an `if` or the value of a match arm as a block: a block as itself, anything else as a block of one
/// statement.
fn as_block(walker: &Walker, branch: Node) -> TreeNode {
    if branch.kind() == "block" {
        walker.block(branch, false)
    } else {
        walker.at("block", branch, vec![walker.statement(branch)])
    }
}

fn label(walker: &Walker, node: Node) -> Option<String> {
    named_children(node)
        .into_iter()
        .find(|kid| kid.kind() == "label")
        .map(|label| walker.text(label))
}

fn range(walker: &Walker, node: Node) -> TreeNode {
    let (mut operator, mut start, mut end) = ("", None, None);
    for kid in children(node) {
        match kid.kind() {
            ".." | "..=" | "..." => operator = kid.kind(),
            _ if !kid.is_named() || walker.grammar.skipped.contains(&kid.kind()) => {}
            _ if operator.is_empty() => start = Some(kid),
            _ => end = Some(kid),
        }
    }
    let ends = [start, end].map(|end| end.map_or_else(none, |end| walker.expression(end)));
    walker.snippet(walker.valued("binary", operator, node, ends.into()), node)
}

fn shaped_by_tokens(walker: &Walker, node: Node) -> Option<TreeNode> {
    let kids = walker.kids(node);
    let tokens: Vec<&str> = children(node)
        .into_iter()
        .filter(|kid| {
            !walker.grammar.skipped.contains(&kid.kind())
                && !matches!(kid.kind(), "(" | ")" | "[" | "]" | "{" | "}" | ",")
        })
        .map(|kid| if kids.contains(&kid) { "." } else { kid.kind() })
        .collect();
    let parts = kids.iter().map(|kid| walker.expression(*kid)).collect();
    (!kids.is_empty()).then(|| {
        walker.snippet(
            walker.valued(
                "expression",
                format!("{} {}", node.kind(), tokens.join(" ")),
                node,
                parts,
            ),
            node,
        )
    })
}

fn closure_header(walker: &Walker, node: Node) -> Option<String> {
    let mut words: Vec<String> = children(node)
        .into_iter()
        .map(|kid| kid.kind())
        .filter(|kind| matches!(*kind, "static" | "async" | "move"))
        .map(String::from)
        .collect();
    words.extend(
        node.child_by_field_name("return_type")
            .map(|result| format!("-> {}", walker.text(result))),
    );
    (!words.is_empty()).then(|| words.join(" "))
}

fn declaration(walker: &Walker, node: Node) -> TreeNode {
    let mut value = walker.field(node, "value");
    if let Some(otherwise) = node.child_by_field_name("alternative") {
        value = walker.valued(
            "expression",
            "let_else",
            node,
            vec![value, walker.block(otherwise, false)],
        );
    }
    walker.at(
        "declare",
        node,
        vec![walker.type_of(node, "type"), walker.field(node, "pattern"), value],
    )
}

/// What an arm matches, then its guard: a pattern cannot be passed as a value, and a part of the guard can.
fn arm_pattern(walker: &Walker, pattern: Node) -> TreeNode {
    let guard = pattern.child_by_field_name("condition");
    let matched = walker
        .kids(pattern)
        .into_iter()
        .find(|kid| Some(*kid) != guard)
        .map_or_else(none, |kid| walker.expression(kid));
    let guard = guard.map_or_else(none, |guard| walker.expression(guard));
    walker.snippet(
        walker.valued("expression", pattern.kind(), pattern, vec![matched, guard]),
        pattern,
    )
}

fn operator(walker: &Walker, node: Node) -> String {
    match node.kind() {
        "try_expression" => "?".to_string(),
        "await_expression" => "await".to_string(),
        "reference_expression" => {
            let tokens = children(node);
            tokens[..tokens.len() - 1]
                .iter()
                .filter(|token| !walker.grammar.skipped.contains(&token.kind()))
                .map(|token| walker.text(*token))
                .collect()
        }
        _ => crate::engine::source::children(node)
            .first()
            .map_or_else(String::new, |first| first.kind().to_string()),
    }
}

impl Hooks for RustHooks<'_> {
    fn expression(&self, walker: &Walker, node: Node) -> Option<TreeNode> {
        match node.kind() {
            "unary_expression" | "reference_expression" | "try_expression" | "await_expression" => {
                let inner = walker
                    .kids(node)
                    .last()
                    .map_or_else(none, |inner| walker.expression(*inner));
                Some(walker.snippet(walker.valued("unary", operator(walker, node), node, vec![inner]), node))
            }
            "closure_expression" => {
                let parameters = node
                    .child_by_field_name("parameters")
                    .map_or_else(none, |list| walker.parameters(list));
                let body = match node.child_by_field_name("body") {
                    Some(body) if body.kind() == "block" => walker.block(body, true),
                    Some(body) => walker.at(
                        "block",
                        body,
                        vec![walker.at("return", body, vec![walker.expression(body)])],
                    ),
                    None => walker.at("block", node, Vec::new()),
                };
                let value = closure_header(walker, node);
                Some(walker.snippet(
                    TreeNode {
                        value,
                        ..walker.at("lambda", node, vec![parameters, body])
                    },
                    node,
                ))
            }
            "range_expression" => Some(range(walker, node)),
            "array_expression" | "range_pattern" | "field_pattern" => shaped_by_tokens(walker, node),
            _ => None,
        }
    }

    fn statement(&self, walker: &Walker, node: Node) -> Option<TreeNode> {
        Some(match node.kind() {
            "let_declaration" => declaration(walker, node),
            "while_expression" => {
                let children = vec![walker.field(node, "condition"), walker.body(node, "body")];
                TreeNode {
                    value: label(walker, node),
                    ..walker.at("while", node, children)
                }
            }
            "for_expression" => {
                let children = vec![
                    none(),
                    walker.field(node, "pattern"),
                    walker.field(node, "value"),
                    walker.body(node, "body"),
                ];
                TreeNode {
                    value: label(walker, node),
                    ..walker.at("foreach", node, children)
                }
            }
            "if_expression" => {
                let otherwise = node
                    .child_by_field_name("alternative")
                    .and_then(|clause| walker.kids(clause).into_iter().next());
                let otherwise = otherwise.map_or_else(none, |branch| as_block(walker, branch));
                walker.at(
                    "if",
                    node,
                    vec![
                        walker.field(node, "condition"),
                        walker.body(node, "consequence"),
                        otherwise,
                    ],
                )
            }
            "loop_expression" => {
                let always = TreeNode {
                    literal: Some("boolean"),
                    value: Some("true".into()),
                    ..walker.at("literal", node, Vec::new())
                };
                TreeNode {
                    value: label(walker, node),
                    ..walker.at("while", node, vec![always, walker.body(node, "body")])
                }
            }
            "match_expression" => {
                let mut children = vec![walker.field(node, "value")];
                let arms = node.child_by_field_name("body").map(named_children).unwrap_or_default();
                for arm in arms.into_iter().filter(|arm| arm.kind() == "match_arm") {
                    let pattern = arm
                        .child_by_field_name("pattern")
                        .map_or_else(none, |pattern| arm_pattern(walker, pattern));
                    let value = arm
                        .child_by_field_name("value")
                        .map_or_else(|| walker.at("block", arm, Vec::new()), |value| as_block(walker, value));
                    children.push(walker.valued("statement", "case", arm, vec![pattern, value]));
                }
                walker.valued("statement", "match", node, children)
            }
            "break_expression" | "continue_expression" => {
                let kind = if node.kind() == "break_expression" {
                    "break"
                } else {
                    "continue"
                };
                let carried = walker
                    .kids(node)
                    .into_iter()
                    .filter(|kid| kid.kind() != "label")
                    .map(|kid| walker.expression(kid))
                    .collect();
                TreeNode {
                    value: label(walker, node),
                    ..walker.at(kind, node, carried)
                }
            }
            "block" => walker.block(node, false),
            "unsafe_block" => walker.block(
                named_children(node)
                    .into_iter()
                    .find(|kid| kid.kind() == "block")
                    .unwrap_or(node),
                false,
            ),
            _ => return None,
        })
    }

    fn label(&self, node: Node) -> Option<String> {
        Some(
            self.names
                .iter()
                .find(|function| function.at == node.start_byte())
                .map_or_else(|| "fn".to_string(), |function| function.function.clone()),
        )
    }

    fn item(&self, walker: &Walker, node: Node) -> Option<String> {
        let reader = self.reader?;
        let node = reader.placed(node)?;
        if node.kind() == "field_expression" {
            return reader.method(node).map(|word| rendered(&[word]));
        }
        let words = reader.words(node, &|_, name| walker.binds(name));
        places_any(&words).then(|| rendered(&words))
    }

    /// A function of a trait can be overridden by its impls.
    fn is_final(&self, node: Node) -> bool {
        !crate::engine::source::parent(node)
            .and_then(crate::engine::source::parent)
            .is_some_and(|holder| holder.kind() == "trait_item")
    }
}

/// The units of the file's functions with a body, named as the structure facts name them.
pub fn units(file: &SourceFile, display: &str) -> Vec<Unit> {
    placed_units(file, display, None)
}

pub fn placed_units<'r>(file: &'r SourceFile, display: &str, reader: Option<&'r Reader<'r>>) -> Vec<Unit> {
    let mut units = crate::near::units::units(
        file,
        display,
        &GRAMMAR,
        &RustHooks {
            names: structure::functions(file),
            reader,
        },
    );
    let mut changing: std::collections::HashMap<u32, std::collections::HashSet<String>> = Default::default();
    crate::engine::source::walk(file.tree.root_node(), |node| {
        if node.kind() == "function_item" {
            changing
                .entry(node.start_position().row as u32 + 1)
                .or_default()
                .extend(super::unstable::names(file, node));
        }
    });
    for unit in &mut units {
        if let Some(names) = unit.start.and_then(|line| changing.get(&line)) {
            unit.changing = names.iter().cloned().collect();
            unit.changing.sort();
        }
    }
    units
}

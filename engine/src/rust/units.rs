//! Rust functions as units for the shared near-duplicate rules: the same tree kinds the TypeScript units use
//! (`function`, `block`, `if`, `foreach`, `call`, `name`...), so one search compares them. A name is `bound` when
//! the function declares it (parameters, `let`, loop and closure patterns, match arms) and `free` otherwise.
use super::structure;
use crate::engine::source::{SourceFile, named_children};
use crate::typescript::structure::reuse::trees::TreeNode;
use crate::typescript::structure::reuse::units::{Unit, token_count};
use std::collections::HashSet;
use tree_sitter::Node;

const SKIPPED: &[&str] = &["line_comment", "block_comment", "attribute_item", "inner_attribute_item"];
const STATEMENTS: &[&str] = &["if_expression", "match_expression", "for_expression", "while_expression", "loop_expression", "return_expression", "break_expression", "continue_expression"];
const PATTERNS: &[(&str, &str)] = &[("let_declaration", "pattern"), ("parameter", "pattern"), ("for_expression", "pattern"), ("let_condition", "pattern"), ("match_pattern", ""), ("closure_parameters", "")];

fn none() -> TreeNode {
    TreeNode { kind: "none", ..TreeNode::default() }
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Trees<'f> {
    file: &'f SourceFile,
    bound: HashSet<String>,
}

/// The names the patterns under `node` declare.
fn declared(file: &SourceFile, node: Node, found: &mut HashSet<String>) {
    let declares = PATTERNS.iter().find(|(kind, _)| *kind == node.kind()).map(|(_, field)| *field);
    let pattern = match declares {
        Some("") => Some(node),
        Some(field) => node.child_by_field_name(field),
        None => None,
    };
    if let Some(pattern) = pattern {
        crate::engine::source::walk(pattern, |inner| {
            if inner.kind() == "identifier" {
                found.insert(file.text_of(inner).to_string());
            }
        });
    }
    for child in named_children(node) {
        declared(file, child, found);
    }
}

impl Trees<'_> {
    fn at(&self, kind: &'static str, node: Node, children: Vec<TreeNode>) -> TreeNode {
        let (start, end) = (node.start_position().row as u32 + 1, node.end_position().row as u32 + 1);
        TreeNode { kind, children, start: Some(start), end: Some(end), ..TreeNode::default() }
    }

    fn valued(&self, kind: &'static str, value: impl Into<String>, node: Node, children: Vec<TreeNode>) -> TreeNode {
        TreeNode { value: Some(value.into()), ..self.at(kind, node, children) }
    }

    fn text(&self, node: Node) -> String {
        flat(self.file.text_of(node))
    }

    fn opaque(&self, kind: &'static str, node: Node) -> TreeNode {
        self.valued(kind, format!("{}:{}", node.kind(), self.text(node)), node, Vec::new())
    }

    fn field(&self, node: Node, field: &str) -> TreeNode {
        node.child_by_field_name(field).map_or_else(none, |child| self.expression(child))
    }

    fn type_of(&self, node: Node, field: &str) -> TreeNode {
        node.child_by_field_name(field).map_or_else(none, |kind| self.valued("type", self.text(kind), kind, Vec::new()))
    }

    fn name(&self, node: Node) -> TreeNode {
        let text = self.file.text_of(node).to_string();
        let binding = if self.bound.contains(&text) { "bound" } else { "free" };
        TreeNode { binding: Some(binding), text: Some(text.clone()), ..self.valued("name", text, node, Vec::new()) }
    }

    fn literal(&self, literal: &'static str, node: Node) -> TreeNode {
        TreeNode { literal: Some(literal), ..self.valued("literal", self.file.text_of(node), node, Vec::new()) }
    }

    fn snippet(&self, mut node: TreeNode, from: Node) -> TreeNode {
        node.text = Some(self.text(from).chars().take(60).collect());
        node
    }

    fn operator(&self, node: Node) -> String {
        node.child_by_field_name("operator").map_or_else(String::new, |operator| operator.kind().to_string())
    }

    fn expression(&self, node: Node) -> TreeNode {
        let kids = || named_children(node).into_iter().filter(|kid| !SKIPPED.contains(&kid.kind())).collect::<Vec<_>>();
        match node.kind() {
            "identifier" => self.name(node),
            "scoped_identifier" => TreeNode { binding: Some("free"), text: Some(self.text(node)), ..self.valued("name", self.text(node), node, Vec::new()) },
            "self" => self.at("this", node, Vec::new()),
            "integer_literal" | "float_literal" => self.literal("number", node),
            "string_literal" | "raw_string_literal" | "char_literal" => self.literal("string", node),
            "boolean_literal" => self.literal("boolean", node),
            "parenthesized_expression" => kids().first().map_or_else(none, |inner| self.expression(*inner)),
            "binary_expression" | "range_expression" => {
                let operator = if node.kind() == "range_expression" { "..".to_string() } else { self.operator(node) };
                let parts = vec![self.field(node, "left"), self.field(node, "right")];
                let parts = if node.kind() == "range_expression" { kids().iter().map(|kid| self.expression(*kid)).chain(std::iter::repeat_with(none)).take(2).collect() } else { parts };
                self.snippet(self.valued("binary", operator, node, parts), node)
            }
            "unary_expression" | "reference_expression" | "try_expression" | "await_expression" => {
                let operator = match node.kind() {
                    "try_expression" => "?".to_string(),
                    "await_expression" => "await".to_string(),
                    "reference_expression" => self.text(node).chars().take_while(|letter| *letter == '&').collect::<String>() + if kids().len() > 1 { "mut" } else { "" },
                    _ => crate::engine::source::children(node).first().map_or_else(String::new, |first| first.kind().to_string()),
                };
                let inner = kids().last().map_or_else(none, |inner| self.expression(*inner));
                self.snippet(self.valued("unary", operator, node, vec![inner]), node)
            }
            "assignment_expression" | "compound_assignment_expr" => {
                let operator = if node.kind() == "assignment_expression" { "=".to_string() } else { self.operator(node) };
                self.snippet(self.valued("assign", operator, node, vec![self.field(node, "left"), self.field(node, "right")]), node)
            }
            "call_expression" => {
                let mut parts = vec![self.field(node, "function")];
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    parts.extend(named_children(arguments).into_iter().filter(|kid| !SKIPPED.contains(&kid.kind())).map(|kid| self.expression(kid)));
                }
                self.snippet(self.at("call", node, parts), node)
            }
            "field_expression" => {
                let field = node.child_by_field_name("field").map_or_else(String::new, |field| self.text(field));
                self.snippet(self.valued("member", field, node, vec![self.field(node, "value")]), node)
            }
            "index_expression" => {
                let parts: Vec<TreeNode> = kids().iter().map(|kid| self.expression(*kid)).chain(std::iter::repeat_with(none)).take(2).collect();
                self.snippet(self.at("index", node, parts), node)
            }
            "closure_expression" => {
                let parameters = node.child_by_field_name("parameters").map_or_else(none, |list| self.parameters(list));
                let body = match node.child_by_field_name("body") {
                    Some(body) if body.kind() == "block" => self.block(body, true),
                    Some(body) => self.at("block", body, vec![self.at("return", body, vec![self.expression(body)])]),
                    None => self.at("block", node, Vec::new()),
                };
                self.snippet(self.at("lambda", node, vec![parameters, body]), node)
            }
            kind if kind.ends_with("_type") || kind == "type_identifier" => self.valued("type", self.text(node), node, Vec::new()),
            "macro_invocation" | "if_expression" | "match_expression" | "loop_expression" | "block" | "unsafe_block" | "async_block" => self.opaque("expression", node),
            kind => match kids().as_slice() {
                [] => self.opaque("expression", node),
                parts => self.snippet(self.valued("expression", kind, node, parts.iter().map(|part| self.expression(*part)).collect()), node),
            },
        }
    }

    fn parameters(&self, list: Node) -> TreeNode {
        let mut children = Vec::new();
        for parameter in named_children(list).into_iter().filter(|kid| !SKIPPED.contains(&kid.kind())) {
            let target = match parameter.kind() {
                "parameter" => self.field(parameter, "pattern"),
                "self_parameter" => self.at("this", parameter, Vec::new()),
                _ => self.expression(parameter),
            };
            children.push(self.at("parameter", parameter, vec![self.type_of(parameter, "type"), target]));
        }
        self.at("parameters", list, children)
    }

    fn block(&self, block: Node, returns: bool) -> TreeNode {
        let kids: Vec<Node> = named_children(block).into_iter().filter(|kid| !SKIPPED.contains(&kid.kind())).collect();
        let mut children = Vec::new();
        for (index, kid) in kids.iter().enumerate() {
            let tail = index + 1 == kids.len() && !matches!(kid.kind(), "expression_statement" | "let_declaration") && !kid.kind().ends_with("_item");
            match kid.kind() {
                "let_declaration" => children.push(self.at("declare", *kid, vec![self.type_of(*kid, "type"), self.field(*kid, "pattern"), self.field(*kid, "value")])),
                "expression_statement" => children.extend(named_children(*kid).first().map(|inner| self.statement(*inner))),
                "empty_statement" => {}
                kind if kind.ends_with("_item") || kind == "macro_definition" => children.push(self.opaque("statement", *kid)),
                _ if tail && returns && !STATEMENTS.contains(&kid.kind()) => children.push(self.at("return", *kid, vec![self.expression(*kid)])),
                _ => children.push(self.statement(*kid)),
            }
        }
        self.at("block", block, children)
    }

    fn body(&self, node: Node, field: &str) -> TreeNode {
        node.child_by_field_name(field).map_or_else(|| self.at("block", node, Vec::new()), |body| self.block(body, false))
    }

    fn statement(&self, node: Node) -> TreeNode {
        match node.kind() {
            "if_expression" => {
                let otherwise = node.child_by_field_name("alternative").and_then(|clause| named_children(clause).into_iter().next());
                let otherwise = otherwise.map_or_else(none, |branch| if branch.kind() == "block" { self.block(branch, false) } else { self.at("block", branch, vec![self.statement(branch)]) });
                self.at("if", node, vec![self.field(node, "condition"), self.body(node, "consequence"), otherwise])
            }
            "while_expression" => self.at("while", node, vec![self.field(node, "condition"), self.body(node, "body")]),
            "loop_expression" => self.at("while", node, vec![TreeNode { literal: Some("boolean"), value: Some("true".into()), ..self.at("literal", node, Vec::new()) }, self.body(node, "body")]),
            "for_expression" => self.at("foreach", node, vec![none(), self.field(node, "pattern"), self.field(node, "value"), self.body(node, "body")]),
            "match_expression" => {
                let mut children = vec![self.field(node, "value")];
                let arms = node.child_by_field_name("body").map(named_children).unwrap_or_default();
                for arm in arms.into_iter().filter(|arm| arm.kind() == "match_arm") {
                    let pattern = arm.child_by_field_name("pattern").map_or_else(none, |pattern| self.opaque("expression", pattern));
                    let value = arm.child_by_field_name("value").map_or_else(|| self.at("block", arm, Vec::new()), |value| if value.kind() == "block" { self.block(value, false) } else { self.at("block", value, vec![self.statement(value)]) });
                    children.push(self.valued("statement", "case", arm, vec![pattern, value]));
                }
                self.valued("statement", "match", node, children)
            }
            "return_expression" => self.at("return", node, vec![named_children(node).first().map_or_else(none, |value| self.expression(*value))]),
            "break_expression" | "continue_expression" => {
                let kind = if node.kind() == "break_expression" { "break" } else { "continue" };
                let label = named_children(node).into_iter().find(|kid| kid.kind() == "label").map(|label| self.text(label));
                TreeNode { value: label, ..self.at(kind, node, Vec::new()) }
            }
            "block" | "unsafe_block" => self.block(if node.kind() == "block" { node } else { named_children(node).into_iter().find(|kid| kid.kind() == "block").unwrap_or(node) }, false),
            _ => self.at("evaluate", node, vec![self.expression(node)]),
        }
    }
}

/// The units of the file's functions with a body, named as the structure facts name them.
pub fn units(file: &SourceFile, display: &str) -> Vec<Unit> {
    let mut seen = std::collections::HashMap::new();
    let mut found = Vec::new();
    let mut functions = Vec::new();
    crate::engine::source::walk(file.tree.root_node(), |node| {
        if node.kind() == "function_item" && node.child_by_field_name("body").is_some() {
            functions.push(node);
        }
    });
    let names = structure::functions(file);
    for node in functions {
        let start = node.start_position().row as u32 + 1;
        let label = names.iter().find(|function| function.start == start).map_or_else(|| "fn".to_string(), |function| function.function.clone());
        let mut bound = HashSet::new();
        declared(file, node, &mut bound);
        let trees = Trees { file, bound };
        let parameters = node.child_by_field_name("parameters").map_or_else(none, |list| trees.parameters(list));
        let body = node.child_by_field_name("body").map_or_else(none, |body| trees.block(body, true));
        let modifiers = named_children(node).into_iter().find(|kid| kid.kind() == "function_modifiers").map(|kid| trees.text(kid));
        let tree = TreeNode { value: modifiers, ..trees.at("function", node, vec![trees.type_of(node, "return_type"), parameters, body]) };
        let count = seen.entry(label.clone()).or_insert(0);
        *count += 1;
        let name = if *count == 1 { label } else { format!("{label}#{count}") };
        let in_trait = crate::engine::source::parent(node).and_then(crate::engine::source::parent).is_some_and(|holder| holder.kind() == "trait_item");
        found.push(Unit { id: format!("{display}#{name}"), file: display.to_string(), name, start: tree.start, end: tree.end, tokens: token_count(file.text_of(node)), is_final: !in_trait, tree });
    }
    found
}

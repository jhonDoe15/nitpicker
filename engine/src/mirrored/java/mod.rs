mod tests;

use super::expression::Expr;
use std::collections::HashMap;
pub use tests::{Tests, tests};
use tree_sitter::{Node, Parser, Tree};

const LIMIT: usize = 200;
const DEPTH: usize = 100;

pub struct Method {
    pub name: String,
    pub parameters: Vec<String>,
    pub returned: Expr,
}

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| !child.kind().ends_with("comment"))
        .collect()
}

pub fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .ok()?;
    parser.parse(text, None)
}

struct Source<'a> {
    text: &'a str,
    owner: &'a str,
    junit4: bool,
}

impl<'a> Source<'a> {
    fn of(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }

    fn field(&self, node: Node, name: &str) -> &'a str {
        node.child_by_field_name(name)
            .map_or("", |part| self.of(part))
    }

    fn receiver(&self, call: Node, depth: usize) -> Expr {
        match call.child_by_field_name("object") {
            Some(object) if self.of(object) != "this" => self.expression(object, depth),
            _ => Expr::Name(self.owner.to_string()),
        }
    }

    fn expression(&self, node: Node, depth: usize) -> Expr {
        if depth > DEPTH {
            return Expr::Unknown;
        }
        let next = |one: Node| self.expression(one, depth + 1);
        match node.kind() {
            "parenthesized_expression" => children(node)
                .first()
                .map_or(Expr::Unknown, |inner| next(*inner)),
            "binary_expression" | "unary_expression" | "ternary_expression" => Expr::Node(
                format!("{}{}", node.kind(), self.field(node, "operator")),
                children(node).into_iter().map(next).collect(),
            ),
            "cast_expression" => Expr::Node(
                format!("cast {}", self.field(node, "type")),
                node.child_by_field_name("value")
                    .map(|value| vec![next(value)])
                    .unwrap_or_default(),
            ),
            "method_invocation" => {
                let mut found = vec![self.receiver(node, depth + 1)];
                found.extend(self.arguments(node).into_iter().map(next));
                Expr::Node(format!("call {}", self.field(node, "name")), found)
            }
            "identifier" | "field_access" => Expr::Name(self.of(node).to_string()),
            "object_creation_expression" => Expr::Node(
                format!("new {}", self.field(node, "type")),
                self.arguments(node).into_iter().map(next).collect(),
            ),
            kind if kind.ends_with("_literal") || kind == "true" || kind == "false" => {
                Expr::Literal(self.of(node).to_string())
            }
            _ => Expr::Unknown,
        }
    }

    fn declared(&self, statement: Node, names: &mut HashMap<String, Expr>) -> bool {
        if statement.kind() != "local_variable_declaration" {
            return false;
        }
        for declarator in children(statement)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator")
        {
            let value = declarator
                .child_by_field_name("value")
                .map_or(Expr::Unknown, |value| {
                    self.expression(value, 0).substituted(names)
                });
            let value = if value.size() > LIMIT {
                Expr::Unknown
            } else {
                value
            };
            names.insert(self.field(declarator, "name").to_string(), value);
        }
        true
    }

    fn method(&self, node: Node) -> Option<Method> {
        let body = children(node.child_by_field_name("body")?);
        let (last, before) = body.split_last()?;
        if last.kind() != "return_statement" {
            return None;
        }
        let mut names = HashMap::new();
        if !before
            .iter()
            .all(|statement| self.declared(*statement, &mut names))
        {
            return None;
        }
        let returned = self
            .expression(*children(*last).first()?, 0)
            .substituted(&names);
        if returned.size() > LIMIT {
            return None;
        }
        let parameters = node
            .child_by_field_name("parameters")
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .map(|parameter| self.field(parameter, "name").to_string())
            .collect();
        Some(Method {
            name: self.field(node, "name").to_string(),
            parameters,
            returned,
        })
    }

    fn arguments(&self, call: Node<'a>) -> Vec<Node<'a>> {
        call.child_by_field_name("arguments")
            .map(children)
            .unwrap_or_default()
    }
}

fn methods<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>, depth: usize) {
    for child in children(node) {
        if child.kind() == "method_declaration" {
            found.push(child);
        } else if depth < DEPTH {
            methods(child, found, depth + 1);
        }
    }
}

pub fn production(owner: &str, text: &str) -> Vec<(String, usize, Option<Method>)> {
    let Some(tree) = parse(text) else {
        return Vec::new();
    };
    let source = Source {
        text,
        owner,
        junit4: false,
    };
    let mut declared = Vec::new();
    children(tree.root_node())
        .into_iter()
        .filter(|one| source.field(*one, "name") == owner)
        .filter_map(|one| one.child_by_field_name("body"))
        .flat_map(children)
        .filter(|member| member.kind() == "method_declaration")
        .for_each(|member| declared.push(member));
    declared
        .into_iter()
        .map(|node| {
            let arity = node
                .child_by_field_name("parameters")
                .map_or(0, |list| children(list).len());
            (
                source.field(node, "name").to_string(),
                arity,
                source.method(node),
            )
        })
        .collect()
}

use super::expression::Expr;
use std::collections::HashMap;
use tree_sitter::{Node, Parser, Tree};

const LIMIT: usize = 200;

pub struct Method {
    pub name: String,
    pub parameters: Vec<String>,
    pub returned: Expr,
}

pub struct Assertion {
    pub line: usize,
    pub expected: Expr,
    pub actual: Expr,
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
}

impl<'a> Source<'a> {
    fn of(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }

    fn field(&self, node: Node, name: &str) -> &'a str {
        node.child_by_field_name(name)
            .map_or("", |part| self.of(part))
    }

    fn expression(&self, node: Node) -> Expr {
        let parts = |nodes: Vec<Node>| nodes.into_iter().map(|one| self.expression(one)).collect();
        match node.kind() {
            "parenthesized_expression" => children(node)
                .first()
                .map_or(Expr::Unknown, |inner| self.expression(*inner)),
            "binary_expression" | "unary_expression" | "ternary_expression" => Expr::Node(
                format!("{}{}", node.kind(), self.field(node, "operator")),
                parts(children(node)),
            ),
            "cast_expression" => Expr::Node(
                format!("cast {}", self.field(node, "type")),
                node.child_by_field_name("value")
                    .map(|value| vec![self.expression(value)])
                    .unwrap_or_default(),
            ),
            "method_invocation" => {
                let mut found: Vec<Expr> = Vec::new();
                if let Some(object) = node.child_by_field_name("object") {
                    let written = self.of(object);
                    let type_like = written.starts_with(char::is_uppercase);
                    if written != "this" && !type_like {
                        found.push(self.expression(object));
                    }
                }
                let arguments = node.child_by_field_name("arguments");
                found.extend(
                    arguments
                        .map(children)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|one| self.expression(one)),
                );
                Expr::Node(format!("call {}", self.field(node, "name")), found)
            }
            "identifier" => Expr::Name(self.of(node).to_string()),
            "field_access" => Expr::Name(self.field(node, "field").to_string()),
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
                    self.expression(value).substituted(names)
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
            .expression(*children(*last).first()?)
            .substituted(&names);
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

    fn compared(&self, call: Node<'a>) -> Option<(Node<'a>, Node<'a>)> {
        let arguments = self.arguments(call);
        match self.field(call, "name") {
            "assertEquals" if arguments.len() >= 2 => Some((arguments[0], arguments[1])),
            "isEqualTo" | "isEqualByComparingTo" | "isCloseTo" => {
                let subject = call.child_by_field_name("object")?;
                (self.field(subject, "name") == "assertThat").then_some(())?;
                Some((*arguments.first()?, *self.arguments(subject).first()?))
            }
            _ => None,
        }
    }

    fn statements(
        &self,
        node: Node<'a>,
        names: &mut HashMap<String, Expr>,
        found: &mut Vec<Assertion>,
    ) {
        for child in children(node) {
            if self.declared(child, names) {
                continue;
            }
            match child.kind() {
                "assignment_expression" | "update_expression" => {
                    if let Some(target) = children(child).first() {
                        names.insert(self.of(*target).to_string(), Expr::Unknown);
                    }
                }
                "method_invocation" => {
                    if let Some((expected, actual)) = self.compared(child) {
                        found.push(Assertion {
                            line: child.start_position().row + 1,
                            expected: self.expression(expected).substituted(names),
                            actual: self.expression(actual).substituted(names),
                        });
                        continue;
                    }
                }
                _ => {}
            }
            self.statements(child, names, found);
        }
    }

    fn is_test(&self, method: Node) -> bool {
        children(method)
            .into_iter()
            .filter(|part| part.kind() == "modifiers")
            .flat_map(children)
            .any(|annotation| self.field(annotation, "name").ends_with("Test"))
    }
}

fn methods<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    for child in children(node) {
        if child.kind() == "method_declaration" {
            found.push(child);
        } else {
            methods(child, found);
        }
    }
}

pub fn production(text: &str) -> Vec<(String, usize, Option<Method>)> {
    let Some(tree) = parse(text) else {
        return Vec::new();
    };
    let source = Source { text };
    let mut declared = Vec::new();
    methods(tree.root_node(), &mut declared);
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

pub fn assertions(text: &str) -> Vec<Assertion> {
    let Some(tree) = parse(text) else {
        return Vec::new();
    };
    let source = Source { text };
    let mut declared = Vec::new();
    methods(tree.root_node(), &mut declared);
    let mut found = Vec::new();
    for method in declared.into_iter().filter(|one| source.is_test(*one)) {
        if let Some(body) = method.child_by_field_name("body") {
            source.statements(body, &mut HashMap::new(), &mut found);
        }
    }
    found
}

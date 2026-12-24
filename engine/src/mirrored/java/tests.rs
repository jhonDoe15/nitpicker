use super::super::expression::Expr;
use super::{DEPTH, Source, children, methods, parse};
use std::collections::HashMap;
use tree_sitter::Node;

pub struct Assertion {
    pub line: usize,
    pub expected: Expr,
    pub actual: Expr,
}

#[derive(Default)]
pub struct Tests {
    pub assertions: Vec<Assertion>,
    pub types: HashMap<String, String>,
    pub imported: Vec<(String, String)>,
}

impl<'a> Source<'a> {
    fn compared(&self, call: Node<'a>) -> Vec<(Node<'a>, Node<'a>)> {
        let arguments = self.arguments(call);
        match self.field(call, "name") {
            "assertEquals" if arguments.len() >= 2 => {
                let message =
                    self.junit4 && arguments.len() >= 3 && arguments[0].kind() == "string_literal";
                let first = usize::from(message);
                let (left, right) = (arguments[first], arguments[first + 1]);
                vec![(left, right), (right, left)]
            }
            "isEqualTo" | "isEqualByComparingTo" | "isCloseTo" => {
                let mut subject = call.child_by_field_name("object");
                while subject.is_some_and(|one| {
                    matches!(
                        self.field(one, "name"),
                        "as" | "describedAs" | "withFailMessage"
                    )
                }) {
                    subject = subject.and_then(|one| one.child_by_field_name("object"));
                }
                let actual = subject
                    .filter(|one| self.field(*one, "name") == "assertThat")
                    .and_then(|one| self.arguments(one).first().copied());
                arguments
                    .first()
                    .zip(actual)
                    .map(|(expected, actual)| vec![(*expected, actual)])
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    fn statements(
        &self,
        node: Node<'a>,
        names: &mut HashMap<String, Expr>,
        found: &mut Vec<Assertion>,
        depth: usize,
    ) {
        if depth > DEPTH {
            return;
        }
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
                "enhanced_for_statement" => {
                    names.insert(self.field(child, "name").to_string(), Expr::Unknown);
                }
                "method_invocation" => {
                    let compared = self.compared(child);
                    if !compared.is_empty() {
                        for (expected, actual) in compared {
                            found.push(Assertion {
                                line: child.start_position().row + 1,
                                expected: self.expression(expected, 0).substituted(names),
                                actual: self.expression(actual, 0).substituted(names),
                            });
                        }
                        continue;
                    }
                    if node.kind() == "expression_statement" {
                        for value in names.values_mut().filter(|value| value.has_call()) {
                            *value = Expr::Unknown;
                        }
                    }
                }
                _ => {}
            }
            self.statements(child, names, found, depth + 1);
        }
    }

    fn typed(&self, node: Node, types: &mut HashMap<String, String>, depth: usize) {
        for child in children(node) {
            if matches!(
                child.kind(),
                "field_declaration" | "local_variable_declaration"
            ) {
                for declarator in children(child)
                    .into_iter()
                    .filter(|part| part.kind() == "variable_declarator")
                {
                    let created = declarator
                        .child_by_field_name("value")
                        .filter(|value| value.kind() == "object_creation_expression");
                    let written = match self.field(child, "type") {
                        "var" => created.map_or("", |value| self.field(value, "type")),
                        written => written,
                    };
                    let name = self.field(declarator, "name").to_string();
                    let known = types.entry(name).or_insert_with(|| written.to_string());
                    if known != written {
                        known.clear();
                    }
                }
            }
            if depth < DEPTH {
                self.typed(child, types, depth + 1);
            }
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

pub fn tests(text: &str) -> Tests {
    let mut found = Tests::default();
    let Some(tree) = parse(text) else {
        return found;
    };
    let source = Source {
        text,
        owner: "",
        junit4: text.contains("org.junit.Assert"),
    };
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("import static ")
            && let Some((owner, member)) = rest.trim_end_matches(';').rsplit_once('.')
        {
            let owner = owner.rsplit('.').next().unwrap_or(owner);
            found.imported.push((owner.to_string(), member.to_string()));
        }
    }
    source.typed(tree.root_node(), &mut found.types, 0);
    let mut declared = Vec::new();
    methods(tree.root_node(), &mut declared, 0);
    for method in declared.into_iter().filter(|one| source.is_test(*one)) {
        if let Some(body) = method.child_by_field_name("body") {
            source.statements(body, &mut HashMap::new(), &mut found.assertions, 0);
        }
    }
    found
}

use super::sites::Site;
use crate::context::calls::{Argument, Constant};
use crate::engine::source::{SourceFile, named_children, parent, walk};
use tree_sitter::Node;

const LITERALS: &[&str] = &[
    "integer_literal",
    "float_literal",
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "boolean_literal",
];

pub fn literal(file: &SourceFile, expression: Node) -> Option<String> {
    let text = || file.text_of(expression).to_string();
    if LITERALS.contains(&expression.kind()) {
        return Some(text());
    }
    let negated = expression.kind() == "unary_expression" && file.text_of(expression).starts_with('-');
    let inner = named_children(expression).into_iter().next();
    let number = inner.is_some_and(|it| matches!(it.kind(), "integer_literal" | "float_literal"));
    (negated && number).then(text)
}

pub fn listed(arguments: Node) -> Vec<Node> {
    let parts = named_children(arguments).into_iter();
    parts
        .filter(|part| !part.kind().ends_with("comment") && part.kind() != "attribute_item")
        .collect()
}

pub fn constant(site: &Site, expression: Node) -> Option<Constant> {
    if let Some(value) = literal(site.file, expression) {
        return Some(value.into());
    }
    if !matches!(expression.kind(), "identifier" | "scoped_identifier") {
        return None;
    }
    let text = site.file.text_of(expression);
    if expression.kind() == "identifier" && visible(site.file, expression, text) {
        return None;
    }
    let path = site.model.resolve(expression)?;
    if let Some(value) = site.table.constants.get(&path) {
        return Some(value.clone().into());
    }
    let variant = site.table.variants.contains(&path);
    let shown = || {
        path.rsplit("::")
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("::")
    };
    variant.then(|| Constant::member(shown(), path.clone()))
}

fn derived(site: &Site, expression: Node, others: &[Node]) -> Option<Argument> {
    let mut current = expression;
    let mut path = Vec::new();
    loop {
        match current.kind() {
            "reference_expression" => current = current.child_by_field_name("value")?,
            "field_expression" => {
                path.push(site.file.text_of(current.child_by_field_name("field")?).to_string());
                current = current.child_by_field_name("value")?;
            }
            "call_expression" if listed(current.child_by_field_name("arguments")?).is_empty() => {
                let function = current.child_by_field_name("function")?;
                if function.kind() != "field_expression" {
                    return None;
                }
                path.push(format!(
                    "{}()",
                    site.file.text_of(function.child_by_field_name("field")?)
                ));
                current = function.child_by_field_name("value")?;
            }
            _ => break,
        }
    }
    if current.kind() != "identifier" || path.is_empty() {
        return None;
    }
    let text = site.file.text_of(current);
    let from = others
        .iter()
        .position(|other| other.kind() == "identifier" && site.file.text_of(*other) == text)?;
    path.reverse();
    Some(Argument::Derived { from, path })
}

pub fn arguments(site: &Site, list: Node) -> Vec<Argument> {
    let all = listed(list);
    all.iter()
        .map(|argument| match constant(site, *argument) {
            Some(value) => Argument::Constant { value },
            None => derived(site, *argument, &all).unwrap_or(Argument::Opaque),
        })
        .collect()
}

fn pattern_binds(file: &SourceFile, pattern: Node, name: &str) -> bool {
    let mut found = false;
    walk(pattern, |leaf| {
        let binder = matches!(leaf.kind(), "identifier" | "shorthand_field_identifier");
        let path = parent(leaf).is_some_and(|above| {
            above.kind() == "scoped_identifier"
                || above.child_by_field_name("type").is_some_and(|it| it.id() == leaf.id())
        });
        found |= binder && !path && file.text_of(leaf) == name;
    });
    found
}

fn field_binds(file: &SourceFile, node: Node, field: &str, name: &str) -> bool {
    node.child_by_field_name(field)
        .is_some_and(|it| pattern_binds(file, it, name))
}

fn conditions_bind(file: &SourceFile, condition: Node, before: usize, name: &str) -> bool {
    let mut found = false;
    walk(condition, |inner| {
        found |=
            inner.kind() == "let_condition" && inner.end_byte() <= before && field_binds(file, inner, "pattern", name);
    });
    found
}

fn arm_binds(file: &SourceFile, arm: Node, child: Node, name: &str) -> bool {
    let Some(pattern) = arm.child_by_field_name("pattern") else {
        return false;
    };
    if pattern.id() == child.id() && pattern.child_by_field_name("condition").is_none() {
        return false;
    }
    let condition = pattern.child_by_field_name("condition");
    let bare = named_children(pattern)
        .into_iter()
        .filter(|part| condition.is_none_or(|it| it.id() != part.id()));
    bare.into_iter().any(|part| pattern_binds(file, part, name))
}

pub fn binds_any(file: &SourceFile, pattern: Node) -> bool {
    let mut names = Vec::new();
    walk(pattern, |leaf| {
        if matches!(leaf.kind(), "identifier" | "shorthand_field_identifier") {
            names.push(file.text_of(leaf));
        }
    });
    let lower = |name: &&str| !name.starts_with(char::is_uppercase);
    names
        .into_iter()
        .filter(lower)
        .any(|name| pattern_binds(file, pattern, name))
}

pub fn visible(file: &SourceFile, node: Node, name: &str) -> bool {
    bound(file, node, name, None)
}

pub fn shadowed(file: &SourceFile, node: Node, name: &str, declaration: Node) -> bool {
    bound(file, node, name, Some(declaration))
}

fn declares(file: &SourceFile, statement: Node, name: &str, before: usize, after: usize) -> bool {
    match statement.kind() {
        "let_declaration" => {
            let between = statement.start_byte() >= after && statement.end_byte() <= before;
            between && field_binds(file, statement, "pattern", name)
        }
        "const_item" | "static_item" => statement
            .child_by_field_name("name")
            .is_some_and(|it| file.text_of(it) == name),
        _ => false,
    }
}

fn bound(file: &SourceFile, node: Node, name: &str, declaration: Option<Node>) -> bool {
    let scope = declaration.and_then(parent).map(|it| it.id());
    let mut child = node;
    while let Some(at) = parent(child) {
        let body = |field| at.child_by_field_name(field).is_some_and(|it| it.id() == child.id());
        let outermost = scope == Some(at.id());
        let after = declaration.filter(|_| outermost).map_or(0, |it| it.end_byte());
        let bound = match at.kind() {
            "block" => {
                let mut cursor = at.walk();
                let mut statements = at.named_children(&mut cursor);
                statements.any(|statement| declares(file, statement, name, child.start_byte(), after))
            }
            "match_arm" => arm_binds(file, at, child, name),
            "if_expression" => body("consequence") && condition_of(file, at, child, name),
            "while_expression" => body("body") && condition_of(file, at, child, name),
            "let_chain" => conditions_bind(file, at, child.start_byte(), name),
            "for_expression" => body("body") && field_binds(file, at, "pattern", name),
            "closure_expression" => body("body") && field_binds(file, at, "parameters", name),
            "function_item" => {
                return at.child_by_field_name("parameters").is_some_and(|it| {
                    named_children(it)
                        .into_iter()
                        .any(|part| field_binds(file, part, "pattern", name))
                });
            }
            _ => false,
        };
        if bound || outermost {
            return bound;
        }
        child = at;
    }
    false
}

fn condition_of(file: &SourceFile, at: Node, child: Node, name: &str) -> bool {
    at.child_by_field_name("condition")
        .is_some_and(|it| conditions_bind(file, it, child.start_byte(), name))
}

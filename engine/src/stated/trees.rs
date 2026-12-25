use super::facts::{Format, Import, Listed, Stated, value_set};
use crate::engine::source::{SourceFile, named_children};
use tree_sitter::Node;

fn place(node: Node) -> (usize, usize) {
    (node.start_position().row + 1, node.start_position().column + 1)
}

fn literal(file: &SourceFile, node: Node) -> Option<String> {
    if !matches!(node.kind(), "string_literal" | "raw_string_literal") {
        return None;
    }
    let text = file.text_of(node);
    let inside = &text[text.find('"')? + 1..text.rfind('"')?];
    Some(if node.kind() == "string_literal" {
        unescaped(inside)
    } else {
        inside.to_string()
    })
}

fn unescaped(written: &str) -> String {
    let mut characters = written.chars();
    let mut value = String::new();
    while let Some(character) = characters.next() {
        if character != '\\' {
            value.push(character);
            continue;
        }
        let escaped = characters.next();
        if !matches!(escaped, Some('\\' | '"')) {
            value.push('\\');
        }
        value.extend(escaped);
    }
    value
}

fn arguments(node: Node) -> Vec<Node> {
    node.child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default()
}

fn format(stated: &mut Stated, node: Node, pattern: String, flags: String) {
    let (line, column) = place(node);
    stated.formats.push(Format {
        pattern,
        flags,
        line,
        column,
    });
}

fn java_values(file: &SourceFile, node: Node) -> Option<Vec<String>> {
    let elements: Vec<Node> = match node.kind() {
        "method_invocation" => {
            let receiver = node.child_by_field_name("object").map(|object| file.text_of(object))?;
            let name = node.child_by_field_name("name").map(|name| file.text_of(name))?;
            if !matches!((receiver, name), ("List" | "Set", "of") | ("Arrays", "asList")) {
                return None;
            }
            arguments(node)
        }
        "array_initializer" => named_children(node),
        "array_creation_expression" => named_children(node.child_by_field_name("value")?),
        _ => return None,
    };
    elements.into_iter().map(|element| literal(file, element)).collect()
}

fn java_annotation(file: &SourceFile, node: Node, stated: &mut Stated) {
    let name = node.child_by_field_name("name").map(|name| file.text_of(name));
    if name.and_then(|name| name.rsplit('.').next()) != Some("Pattern") {
        return;
    }
    let value_of = |key| {
        arguments(node).into_iter().find_map(|pair| {
            let written = pair.child_by_field_name("key").map(|written| file.text_of(written));
            pair.child_by_field_name("value").filter(|_| written == Some(key))
        })
    };
    if let Some(pattern) = value_of("regexp").and_then(|value| literal(file, value)) {
        let flags = value_of("flags")
            .map(|flags| file.text_of(flags).to_string())
            .unwrap_or_default();
        format(stated, node, pattern, flags);
    }
}

fn java_node(file: &SourceFile, node: Node, stated: &mut Stated) {
    match node.kind() {
        "method_invocation" => {
            let text = |field| node.child_by_field_name(field).map(|child| file.text_of(child));
            let given = arguments(node);
            let flags = match (text("object"), text("name"), given.len()) {
                (Some("Pattern"), Some("compile"), _) => Some(
                    given
                        .get(1)
                        .map(|flags| file.text_of(*flags).to_string())
                        .unwrap_or_default(),
                ),
                (Some("Pattern"), Some("matches"), 2) => Some(String::new()),
                (Some("Pattern"), ..) | (None, ..) => None,
                (_, Some("matches"), 1) | (_, Some("replaceAll" | "replaceFirst"), 2) | (_, Some("split"), 1 | 2) => {
                    Some(String::new())
                }
                _ => None,
            };
            if let (Some(flags), Some(pattern)) = (flags, given.first().and_then(|first| literal(file, *first))) {
                format(stated, node, pattern, flags);
            }
        }
        "annotation" => java_annotation(file, node, stated),
        "variable_declarator" => {
            let name = node
                .child_by_field_name("name")
                .map(|name| file.text_of(name).to_string());
            let values = node
                .child_by_field_name("value")
                .and_then(|value| java_values(file, value))
                .and_then(value_set);
            if let (Some(name), Some(values)) = (name, values) {
                let (line, column) = place(node);
                stated.restatements.push(Listed {
                    name,
                    values,
                    line,
                    column,
                });
            }
        }
        "enum_declaration" => {
            let name = node
                .child_by_field_name("name")
                .map(|name| file.text_of(name).to_string());
            let constants: Vec<String> = node
                .child_by_field_name("body")
                .map(|body| {
                    named_children(body)
                        .into_iter()
                        .filter(|child| child.kind() == "enum_constant")
                        .filter_map(|constant| constant.child_by_field_name("name"))
                        .map(|constant| file.text_of(constant).to_string())
                        .collect()
                })
                .unwrap_or_default();
            if let (Some(name), Some(values)) = (name, value_set(constants)) {
                let (line, column) = place(node);
                stated.sources.push(Listed {
                    name,
                    values,
                    line,
                    column,
                });
            }
        }
        "import_declaration" => {
            let imported = named_children(node).first().map(|name| file.text_of(*name).to_string());
            if let Some(module) = imported.clone() {
                library(stated, node, module);
            }
            stated.imports.extend(imported);
        }
        _ => {}
    }
}

fn library(stated: &mut Stated, node: Node, module: String) {
    let (line, column) = place(node);
    stated.libraries.push(Import { module, line, column });
}

fn used_paths(file: &SourceFile, node: Node) -> Vec<String> {
    match node.kind() {
        "use_list" => named_children(node)
            .into_iter()
            .flat_map(|child| used_paths(file, child))
            .collect(),
        "use_as_clause" => node
            .child_by_field_name("path")
            .map(|path| used_paths(file, path))
            .unwrap_or_default(),
        _ => vec![file.text_of(node).trim_start_matches("::").to_string()],
    }
}

fn rust_node(file: &SourceFile, node: Node, stated: &mut Stated) {
    if node.kind() == "use_declaration" {
        for path in node
            .child_by_field_name("argument")
            .map(|argument| used_paths(file, argument))
            .unwrap_or_default()
        {
            library(stated, node, path);
        }
    }
    if node.kind() == "mod_item" {
        let name = node
            .child_by_field_name("name")
            .map(|name| file.text_of(name).to_string());
        stated.imports.extend(name);
    }
    if node.kind() != "call_expression" {
        return;
    }
    let Some(function) = node
        .child_by_field_name("function")
        .map(|function| file.text_of(function))
    else {
        return;
    };
    if function != "Regex::new" && !function.ends_with("::Regex::new") {
        return;
    }
    let Some(first) = arguments(node).first().copied() else {
        return;
    };
    let kind = if function.contains("bytes::") { "bytes" } else { "" };
    if let Some(pattern) = literal(file, first) {
        format(stated, node, pattern, kind.to_string());
    }
}

fn test_attribute(text: &str) -> bool {
    let inside = text.trim_start_matches(['#', '!', '[']);
    let path = inside.split(['(', ']']).next().unwrap_or(inside);
    inside.starts_with("cfg(test") || inside.starts_with("cfg(all(test") || path.ends_with("test")
}

fn rust_test(file: &SourceFile, node: Node) -> bool {
    let inner = named_children(node)
        .into_iter()
        .any(|child| child.kind() == "inner_attribute_item" && test_attribute(file.text_of(child)));
    let mut before = node.prev_named_sibling();
    while let Some(sibling) = before {
        match sibling.kind() {
            "attribute_item" if test_attribute(file.text_of(sibling)) => return true,
            "attribute_item" | "line_comment" | "block_comment" => before = sibling.prev_named_sibling(),
            _ => break,
        }
    }
    inner
}

pub fn read(file: &SourceFile, rust: bool, stated: &mut Stated) {
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if rust && rust_test(file, node) {
            continue;
        }
        if rust {
            rust_node(file, node, stated);
        } else {
            java_node(file, node, stated);
        }
        pending.extend(named_children(node));
    }
}

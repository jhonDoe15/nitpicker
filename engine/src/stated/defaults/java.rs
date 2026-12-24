use super::super::facts::{Default, Namespace, Stated};
use crate::engine::source::{SourceFile, named_children};
use std::collections::HashSet;
use tree_sitter::Node;

const ENVIRONMENTS: [&str; 2] = ["Environment", "ConfigurableEnvironment"];
const EXAMPLE_FOLDERS: [&str; 3] = ["example", "examples", "samples"];

fn string<'f>(file: &'f SourceFile, node: Node) -> Option<&'f str> {
    let text = file.text_of(node);
    (node.kind() == "string_literal" && !text.starts_with("\"\"\"") && !text.contains('\\'))
        .then(|| &text[1..text.len() - 1])
}

fn literal<'f>(file: &'f SourceFile, node: Node) -> Option<&'f str> {
    match node.kind() {
        "string_literal" => string(file, node),
        "decimal_integer_literal" | "decimal_floating_point_literal" | "true" | "false" => Some(file.text_of(node)),
        _ => None,
    }
}

fn push(stated: &mut Stated, node: Node, namespace: Namespace, key: &str, value: &str) {
    let (line, column) = (node.start_position().row + 1, node.start_position().column + 1);
    let (key, value) = (key.to_string(), value.to_string());
    stated.defaults.push(Default { namespace, key, value, line, column });
}

fn is_key(written: &str) -> bool {
    !written.is_empty() && written.chars().all(|it| it.is_ascii_alphanumeric() || "._-[]".contains(it))
}

fn placeholders(written: &str) -> impl Iterator<Item = (&str, &str)> {
    written.split("${").skip(1).filter_map(|rest| {
        let inside = &rest[..rest.find('}')?];
        let (key, value) = inside.split_once(':')?;
        is_key(key).then_some((key, value))
    })
}

fn annotation_name<'f>(file: &'f SourceFile, node: Node) -> &'f str {
    let name = node.child_by_field_name("name").map(|name| file.text_of(name)).unwrap_or_default();
    name.rsplit('.').next().unwrap_or(name)
}

fn value_annotation(file: &SourceFile, node: Node, stated: &mut Stated) {
    if annotation_name(file, node) != "Value" {
        return;
    }
    let Some(given) = node.child_by_field_name("arguments") else {
        return;
    };
    for argument in named_children(given) {
        let argument = argument.child_by_field_name("value").unwrap_or(argument);
        for (key, value) in string(file, argument).into_iter().flat_map(placeholders) {
            push(stated, node, Namespace::Property, key, value);
        }
    }
}

fn namespace(file: &SourceFile, call: Node, environments: &HashSet<&str>) -> Option<Namespace> {
    let object = file.text_of(call.child_by_field_name("object")?);
    let name = file.text_of(call.child_by_field_name("name")?);
    let spring =
        environments.contains(object.strip_prefix("this.").unwrap_or(object)) || object.ends_with("getEnvironment()");
    match (object, name) {
        ("System", "getProperty") => Some(Namespace::Property),
        ("System.getenv()", "getOrDefault") => Some(Namespace::Environment),
        (_, "getProperty") if spring => Some(Namespace::Property),
        _ => None,
    }
}

fn call(file: &SourceFile, node: Node, environments: &HashSet<&str>, stated: &mut Stated) {
    let Some(namespace) = namespace(file, node, environments) else {
        return;
    };
    let given = node.child_by_field_name("arguments").map(named_children).unwrap_or_default();
    let (Some(first), Some(last)) = (given.first(), given.last()) else {
        return;
    };
    let typed = given.len() == 3 && given[1].kind() == "class_literal";
    if given.len() != 2 && !typed {
        return;
    }
    if let (Some(key), Some(value)) = (string(file, *first), literal(file, *last)) {
        push(stated, node, namespace, key, value);
    }
}

fn environment_names<'f>(file: &'f SourceFile) -> HashSet<&'f str> {
    let mut names = HashSet::new();
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        let typed = node.child_by_field_name("type").is_some_and(|it| ENVIRONMENTS.contains(&file.text_of(it)));
        if typed {
            let declarators = named_children(node).into_iter().filter(|it| it.kind() == "variable_declarator");
            let named = declarators.chain([node]).filter_map(|it| it.child_by_field_name("name"));
            names.extend(named.map(|name| file.text_of(name)));
        }
        pending.extend(named_children(node));
    }
    names
}

fn profiled(file: &SourceFile, node: Node) -> bool {
    named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "modifiers")
        .flat_map(named_children)
        .any(|it| matches!(it.kind(), "annotation" | "marker_annotation") && annotation_name(file, it) == "Profile")
}

pub fn read(file: &SourceFile, stated: &mut Stated) {
    if stated.file.split('/').any(|folder| EXAMPLE_FOLDERS.contains(&folder)) {
        return;
    }
    let environments = environment_names(file);
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if profiled(file, node) {
            continue;
        }
        match node.kind() {
            "annotation" => value_annotation(file, node, stated),
            "method_invocation" => call(file, node, &environments, stated),
            _ => {}
        }
        pending.extend(named_children(node));
    }
}

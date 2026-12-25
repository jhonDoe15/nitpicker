use super::super::facts::{Fallback, Namespace, Stated};
use crate::engine::source::{SourceFile, named_children};
use std::collections::HashSet;
use tree_sitter::Node;

const ENVIRONMENTS: [&str; 2] = ["Environment", "ConfigurableEnvironment"];
const SPRING_PACKAGE: &str = "org.springframework.core.env.";
const EXAMPLE_FOLDERS: [&str; 3] = ["example", "examples", "samples"];

fn string<'f>(file: &'f SourceFile, node: Node) -> Option<&'f str> {
    let text = file.text_of(node);
    (node.kind() == "string_literal" && !text.starts_with("\"\"\"") && !text.contains('\\'))
        .then(|| &text[1..text.len() - 1])
}

fn literal<'f>(file: &'f SourceFile, node: Node) -> Option<&'f str> {
    let text = file.text_of(node);
    match node.kind() {
        "string_literal" => string(file, node),
        "decimal_integer_literal" => Some(text.trim_end_matches(['l', 'L'])),
        "decimal_floating_point_literal" => Some(text.trim_end_matches(['f', 'F', 'd', 'D'])),
        "true" | "false" => Some(text),
        "unary_expression" => {
            let operand = node.child_by_field_name("operand")?;
            (text.starts_with('-') && operand.kind().starts_with("decimal_"))
                .then(|| text.trim_end_matches(['l', 'L', 'f', 'F', 'd', 'D']))
        }
        _ => None,
    }
}

struct Found<'k> {
    node: Node<'k>,
    namespace: Namespace,
    conditional: bool,
}

fn push(stated: &mut Stated, found: &Found, key: &str, value: &str) {
    if value.contains('{') {
        return;
    }
    let start = found.node.start_position();
    let (key, value) = (key.to_string(), value.to_string());
    let (namespace, conditional) = (found.namespace, found.conditional);
    stated.defaults.push(Fallback {
        namespace,
        key,
        value,
        conditional,
        line: start.row + 1,
        column: start.column + 1,
    });
}

fn is_key(written: &str) -> bool {
    !written.is_empty()
        && written
            .chars()
            .all(|it| it.is_ascii_alphanumeric() || "._-[]".contains(it))
}

fn placeholders(written: &str) -> impl Iterator<Item = (&str, &str)> {
    written.split("${").skip(1).filter_map(|rest| {
        let inside = &rest[..rest.find('}')?];
        let (key, value) = inside.split_once(':')?;
        is_key(key).then_some((key, value))
    })
}

fn annotation_name<'f>(file: &'f SourceFile, node: Node) -> &'f str {
    let name = node
        .child_by_field_name("name")
        .map(|name| file.text_of(name))
        .unwrap_or_default();
    name.rsplit('.').next().unwrap_or(name)
}

fn value_annotation(file: &SourceFile, node: Node, conditional: bool, stated: &mut Stated) {
    if annotation_name(file, node) != "Value" {
        return;
    }
    let Some(given) = node.child_by_field_name("arguments") else {
        return;
    };
    let found = Found {
        node,
        namespace: Namespace::Property,
        conditional,
    };
    for argument in named_children(given) {
        let argument = argument.child_by_field_name("value").unwrap_or(argument);
        for (key, value) in string(file, argument).into_iter().flat_map(placeholders) {
            push(stated, &found, key, value);
        }
    }
}

fn namespace(file: &SourceFile, call: Node, environments: &HashSet<&str>) -> Option<Namespace> {
    let object = file.text_of(call.child_by_field_name("object")?);
    let object = object.strip_prefix("java.lang.").unwrap_or(object);
    let name = file.text_of(call.child_by_field_name("name")?);
    match (object, name) {
        ("System", "getProperty") => Some(Namespace::Property),
        ("System.getenv()", "getOrDefault") => Some(Namespace::Environment),
        (_, "getProperty") if environments.contains(object.strip_prefix("this.").unwrap_or(object)) => {
            Some(Namespace::Property)
        }
        _ => None,
    }
}

fn call(file: &SourceFile, node: Node, environments: &HashSet<&str>, conditional: bool, stated: &mut Stated) {
    let Some(namespace) = namespace(file, node, environments) else {
        return;
    };
    let given = node
        .child_by_field_name("arguments")
        .map(named_children)
        .unwrap_or_default();
    let (Some(first), Some(last)) = (given.first(), given.last()) else {
        return;
    };
    let typed = given.len() == 3 && given[1].kind() == "class_literal";
    if given.len() != 2 && !typed {
        return;
    }
    if let (Some(key), Some(value)) = (string(file, *first), literal(file, *last)) {
        push(
            stated,
            &Found {
                node,
                namespace,
                conditional,
            },
            key,
            value,
        );
    }
}

fn spring_types<'f>(file: &'f SourceFile) -> HashSet<String> {
    let imports = named_children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "import_declaration");
    let mut types: HashSet<String> = ENVIRONMENTS
        .iter()
        .map(|name| format!("{SPRING_PACKAGE}{name}"))
        .collect();
    for import in imports {
        let text = file.text_of(import).trim_end_matches(';');
        let Some(imported) = text
            .split_whitespace()
            .last()
            .and_then(|name| name.strip_prefix(SPRING_PACKAGE))
        else {
            continue;
        };
        types.extend(
            ENVIRONMENTS
                .iter()
                .filter(|name| imported == "*" || imported == **name)
                .map(|it| it.to_string()),
        );
    }
    types
}

fn environment_names<'f>(file: &'f SourceFile) -> HashSet<&'f str> {
    let types = spring_types(file);
    let (mut spring, mut other) = (HashSet::new(), HashSet::new());
    let mut pending = vec![file.tree.root_node()];
    while let Some(node) = pending.pop() {
        if let Some(declared) = node.child_by_field_name("type") {
            let names = if types.contains(file.text_of(declared)) {
                &mut spring
            } else {
                &mut other
            };
            let declarators = named_children(node)
                .into_iter()
                .filter(|it| it.kind() == "variable_declarator");
            let named = declarators.chain([node]).filter(|it| it.kind() != "method_declaration");
            names.extend(
                named
                    .filter_map(|it| it.child_by_field_name("name"))
                    .map(|name| file.text_of(name)),
            );
        }
        pending.extend(named_children(node));
    }
    spring.difference(&other).copied().collect()
}

fn annotated(file: &SourceFile, node: Node, wanted: fn(&str) -> bool) -> bool {
    named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "modifiers")
        .flat_map(named_children)
        .any(|it| matches!(it.kind(), "annotation" | "marker_annotation") && wanted(annotation_name(file, it)))
}

fn outside_production(path: &str) -> bool {
    let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
    let folders: Vec<&str> = folders.split('/').collect();
    let source = folders.iter().position(|folder| *folder == "src");
    let other_set = source
        .and_then(|at| folders.get(at + 1))
        .is_some_and(|set| *set != "main");
    let example = folders[..source.unwrap_or(folders.len())]
        .iter()
        .any(|folder| EXAMPLE_FOLDERS.contains(folder));
    other_set || example || name.ends_with("ITCase.java")
}

pub fn read(file: &SourceFile, stated: &mut Stated) {
    if outside_production(&stated.file) {
        return;
    }
    let environments = environment_names(file);
    let mut pending = vec![(file.tree.root_node(), false)];
    while let Some((node, outer)) = pending.pop() {
        if annotated(file, node, |name| name == "Profile") {
            continue;
        }
        let conditional = outer || annotated(file, node, |name| name.starts_with("Conditional"));
        match node.kind() {
            "annotation" => value_annotation(file, node, conditional, stated),
            "method_invocation" => call(file, node, &environments, conditional, stated),
            _ => {}
        }
        pending.extend(named_children(node).into_iter().map(|child| (child, conditional)));
    }
}

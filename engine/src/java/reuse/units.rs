//! The methods, constructors and lambda fields of a Java file as units for the near-duplicate rules: port of
//! `tree/units.mts` and `tree/unit-driver.mts`. A unit is named by its class path and its parameter types
//! (`Outer.Inner.name(int,String)`), and carries the tree of its body.
use super::context::Context;
use super::names::{ClassScope, FileScope, Names, bound_names, class_scope, file_scope};
use super::nodes::{at, code_children, field, present, required, stripped, text};
use crate::typescript::structure::reuse::trees::{TreeNode, is_space, none};
use crate::typescript::structure::reuse::units::Unit;
use std::collections::HashMap;
use std::rc::Rc;
use tree_sitter::Node;

const TYPE_DECLARATIONS: &[&str] = &["class_declaration", "interface_declaration", "enum_declaration", "record_declaration", "annotation_type_declaration"];
const UNIT_TYPES: &[&str] = &["method_declaration", "constructor_declaration", "compact_constructor_declaration"];
const CLOSED_MODIFIERS: &[&str] = &["private", "static", "final"];

/// Where a node stands: the class path before it and the names its enclosing classes give.
#[derive(Clone)]
struct Place {
    qualifier: Rc<str>,
    scope: Rc<ClassScope>,
}

struct Root<'t> {
    node: Node<'t>,
    label: String,
    scope: Rc<ClassScope>,
}

/// Counts what the analyzer's token pattern matches: words, quoted strings, and any other character that is not
/// white space. A quote with no closing quote on its line of escapes is a token of its own.
fn token_count(source: &str) -> usize {
    let characters: Vec<char> = source.chars().collect();
    let word = |character: char| character.is_ascii_alphanumeric() || character == '_' || character == '$';
    let (mut count, mut index) = (0, 0);
    while index < characters.len() {
        let character = characters[index];
        if word(character) {
            while index < characters.len() && word(characters[index]) {
                index += 1;
            }
        } else if matches!(character, '"' | '\'') {
            let mut end = index + 1;
            let closed = loop {
                match characters.get(end) {
                    None => break false,
                    Some('\\') => match characters.get(end + 1) {
                        Some('\n' | '\r' | '\u{2028}' | '\u{2029}') | None => break false,
                        Some(_) => end += 2,
                    },
                    Some(found) if *found == character => break true,
                    Some(_) => end += 1,
                }
            };
            index = if closed { end + 1 } else { index + 1 };
        } else {
            index += 1;
            if is_space(character) {
                continue;
            }
        }
        count += 1;
    }
    count
}

fn joined(qualifier: &str, part: &str) -> String {
    if qualifier.is_empty() { part.to_string() } else { format!("{qualifier}.{part}") }
}

fn is_final(src: &str, node: Node) -> bool {
    node.kind() == "method_declaration"
        && code_children(node)
            .into_iter()
            .find(|child| child.kind() == "modifiers")
            .is_some_and(|modifiers| text(src, modifiers).split(is_space).any(|word| CLOSED_MODIFIERS.contains(&word)))
}

fn parameter_types(src: &str, node: Node) -> String {
    let Some(parameters) = field(node, "parameters") else { return String::new() };
    code_children(parameters)
        .into_iter()
        .filter(|parameter| parameter.kind() != "receiver_parameter")
        .map(|parameter| {
            let kind = field(parameter, "type").or_else(|| code_children(parameter).into_iter().find(|child| child.kind() != "modifiers"));
            stripped(text(src, present(kind)))
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn unit_label(src: &str, node: Node, qualifier: &str) -> String {
    if node.kind() == "lambda_expression" {
        return qualifier.to_string();
    }
    let name = if node.kind() == "method_declaration" { text(src, required(node, "name")) } else { "<init>" };
    joined(qualifier, &format!("{name}({})", parameter_types(src, node)))
}

fn anonymous_label(src: &str, node: Node, qualifier: &str) -> String {
    let owner = match node.parent().filter(|parent| parent.kind() == "variable_declarator") {
        Some(parent) => text(src, required(parent, "name")).to_string(),
        None => format!("new {}", stripped(text(src, required(node, "type")))),
    };
    joined(qualifier, &owner)
}

fn is_unit(node: Node) -> bool {
    if UNIT_TYPES.contains(&node.kind()) {
        return field(node, "body").is_some();
    }
    node.kind() == "lambda_expression" && node.parent().is_some_and(|parent| parent.kind() == "variable_declarator")
}

/// The place inside `node` when it opens a class path or a class body, `None` when it leaves the place as it is.
fn place_in(src: &str, prefix: &str, node: Node, place: &Place) -> Option<Place> {
    let kind = node.kind();
    if TYPE_DECLARATIONS.contains(&kind) {
        let qualifier = joined(&place.qualifier, text(src, required(node, "name")));
        let scope = class_scope(src, &place.scope, &format!("{prefix}{qualifier}"), field(node, "body"));
        return Some(Place { qualifier: qualifier.into(), scope: Rc::new(scope) });
    }
    if kind == "object_creation_expression" || kind == "enum_constant" {
        let body = code_children(node).into_iter().find(|child| child.kind() == "class_body").or_else(|| field(node, "body"))?;
        let qualifier = if kind == "enum_constant" { joined(&place.qualifier, text(src, required(node, "name"))) } else { anonymous_label(src, node, &place.qualifier) };
        let scope = class_scope(src, &place.scope, &format!("{prefix}{qualifier}"), Some(body));
        return Some(Place { qualifier: qualifier.into(), scope: Rc::new(scope) });
    }
    if kind == "variable_declarator" && field(node, "value").is_some_and(|value| value.kind() == "lambda_expression") {
        return Some(Place { qualifier: joined(&place.qualifier, text(src, required(node, "name"))).into(), scope: place.scope.clone() });
    }
    None
}

/// The nodes that are units, in the order of the source. A unit is not searched for units of its own.
fn unit_roots<'t>(src: &str, program: Node<'t>, prefix: &str) -> Vec<Root<'t>> {
    let start = Place { qualifier: "".into(), scope: Rc::new(ClassScope::default()) };
    let mut pending = vec![(program, start)];
    let mut roots = Vec::new();
    let mut index = 0;
    while index < pending.len() {
        let (node, place) = (pending[index].0, pending[index].1.clone());
        index += 1;
        if node.id() != program.id() && is_unit(node) {
            roots.push(Root { node, label: unit_label(src, node, &place.qualifier), scope: place.scope });
            continue;
        }
        let inner = place_in(src, prefix, node, &place).unwrap_or(place);
        pending.extend(code_children(node).into_iter().map(|child| (child, inner.clone())));
    }
    roots.sort_by_key(|root| root.node.start_byte());
    roots
}

fn function_of(context: &Context, node: Node) -> TreeNode {
    if node.kind() == "lambda_expression" {
        let mut parts = context.lambda_of(node).children.into_iter();
        let (parameters, body) = (present(parts.next()), present(parts.next()));
        let block = if body.kind == "block" { body } else { at("block", node, vec![at("return", node, vec![body])]) };
        return at("function", node, vec![none(), parameters, block]);
    }
    let parameters = field(node, "parameters");
    let list: Vec<Node> = parameters.map(|list| code_children(list).into_iter().filter(|child| child.kind() != "receiver_parameter").collect::<Vec<_>>()).unwrap_or_default();
    let converted = list.into_iter().map(|parameter| context.annotated_rest_parameter(parameter).unwrap_or_else(|| context.get(parameter))).collect();
    at(
        "function",
        node,
        vec![context.type_node(field(node, "type")), at("parameters", parameters.unwrap_or(node), converted), context.get(required(node, "body"))],
    )
}

fn unit_of(src: &str, file: &FileScope, root: Root) -> Unit {
    let names = Names { bound: bound_names(src, root.node), scope: &root.scope, file };
    let tree = function_of(&Context { src, names }, root.node);
    Unit {
        id: String::new(),
        file: String::new(),
        name: root.label,
        start: tree.start,
        end: tree.end,
        tokens: token_count(text(src, root.node)),
        is_final: is_final(src, root.node),
        tree,
    }
}

/// Every unit of the file, named `Outer.name(types)`; a name that comes again gets `#2`, `#3`... and the id is the
/// reported path and the name.
pub fn java_units(src: &str, program: Node, display: &str) -> Vec<Unit> {
    let file = file_scope(src, program);
    let prefix = if file.package.is_empty() { String::new() } else { format!("{}.", file.package) };
    let mut seen: HashMap<String, usize> = HashMap::new();
    unit_roots(src, program, &prefix)
        .into_iter()
        .map(|root| {
            let mut unit = unit_of(src, &file, root);
            let count = seen.entry(unit.name.clone()).or_insert(0);
            *count += 1;
            if *count > 1 {
                unit.name = format!("{}#{count}", unit.name);
            }
            unit.id = format!("{display}#{}", unit.name);
            unit.file = display.to_string();
            unit
        })
        .collect()
}

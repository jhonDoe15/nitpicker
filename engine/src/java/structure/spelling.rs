//! How `java-structure` spells types: as javac's `toString` of a type tree does, and with the type arguments and
//! annotations erased.
use super::{children, compact, is_comment, named_children};
use crate::engine::runner::parse_text;
use crate::engine::source::{Names, SourceFile, walk};
use crate::java::Java;
use crate::java::errorprone::javac_print::annotation_printed;
use std::collections::HashMap;
use tree_sitter::Node;

/// A type variable in scope: its name and the first bound, if any.
pub type Variables<'t> = HashMap<String, Option<Node<'t>>>;

pub fn named_parts<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    named_children(node)
        .into_iter()
        .filter(|child| !is_comment(*child))
        .collect()
}

fn is_annotation(node: Node) -> bool {
    matches!(node.kind(), "annotation" | "marker_annotation")
}

/// The annotations among the nodes, each as javac prints it and followed by a blank.
fn annotations(file: &SourceFile, nodes: &[Node]) -> String {
    nodes
        .iter()
        .filter(|node| is_annotation(**node))
        .map(|node| annotation_printed(file, *node) + " ")
        .collect()
}

/// The arrays a parameter declares around its written type: `inner` for the `[]` after its name, which javac puts
/// next to the element type, and `spread` for `...`, as javac prints it.
#[derive(Default)]
pub struct Arrays<'t> {
    inner: Option<Node<'t>>,
    spread: Option<String>,
}

impl<'t> Arrays<'t> {
    pub fn of(parameter: Node<'t>) -> Arrays<'t> {
        Arrays {
            inner: parameter.child_by_field_name("dimensions"),
            spread: None,
        }
    }

    pub fn of_spread(file: &SourceFile, parameter: Node<'t>, written: Node) -> Arrays<'t> {
        let parts = children(parameter);
        let declarator = parts.iter().find(|part| part.kind() == "variable_declarator");
        let dots = parts.iter().find(|part| part.kind() == "...").expect("...");
        Arrays {
            inner: declarator.and_then(|declarator| declarator.child_by_field_name("dimensions")),
            spread: Some(spread_dimension(&file.text[written.end_byte()..dots.start_byte()])),
        }
    }

    pub fn printed(&self, file: &SourceFile, node: Node) -> String {
        let (element, own) = match node.kind() {
            "array_type" => (
                node.child_by_field_name("element").expect("element"),
                node.child_by_field_name("dimensions"),
            ),
            _ => (node, None),
        };
        let spread = self.spread.as_deref().unwrap_or_default();
        format!(
            "{}{}{}{spread}",
            print_type(file, element),
            dimensions(file, self.inner),
            dimensions(file, own)
        )
    }

    pub fn erased(&self, file: &SourceFile, node: Node, variables: &Variables) -> String {
        let extra = count(self.inner) + usize::from(self.spread.is_some());
        format!("{}{}", erased_name(file, node, variables), "[]".repeat(extra))
    }
}

fn count(dimensions: Option<Node>) -> usize {
    dimensions.map_or(0, |list| {
        children(list).iter().filter(|part| part.kind() == "[").count()
    })
}

fn dimension(annotations: &str) -> String {
    if annotations.is_empty() {
        "[]".to_string()
    } else {
        format!(" {annotations}[]")
    }
}

fn dimensions(file: &SourceFile, node: Option<Node>) -> String {
    let parts = node.map(children).unwrap_or_default();
    parts
        .split_inclusive(|part| part.kind() == "]")
        .filter(|one| one.iter().any(|part| part.kind() == "["))
        .map(|one| dimension(&annotations(file, one)))
        .collect()
}

/// The array of a `...` with this text between it and the type. The grammar text leaves out the annotations there, so
/// they are read as those of a `[]`.
fn spread_dimension(before: &str) -> String {
    if !before.contains('@') {
        return dimension("");
    }
    let text = format!("class A {{ void a(A {before} [] a) {{}} }}");
    let Some(tree) = parse_text(&text, &Java) else {
        return dimension("");
    };
    let file = SourceFile {
        path: String::new(),
        text,
        tree,
        names: Names::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let mut printed = String::new();
    walk(file.tree.root_node(), |node| {
        if node.kind() == "dimensions" && printed.is_empty() {
            printed = dimensions(&file, Some(node));
        }
    });
    printed
}

/// javac's `toString` of a type tree.
pub fn print_type(file: &SourceFile, node: Node) -> String {
    match node.kind() {
        "scoped_type_identifier" | "scoped_identifier" => {
            let parts = named_parts(node);
            let (scope, rest) = parts.split_first().expect("scope");
            let name = rest.last().map_or_else(String::new, |name| compact(file, *name));
            format!("{}.{}{name}", print_type(file, *scope), annotations(file, rest))
        }
        "generic_type" => {
            let parts = named_parts(node);
            let arguments = parts
                .iter()
                .skip(1)
                .flat_map(|list| named_parts(*list))
                .map(|argument| print_type(file, argument));
            format!(
                "{}<{}>",
                print_type(file, parts[0]),
                arguments.collect::<Vec<_>>().join(", ")
            )
        }
        "array_type" => Arrays::default().printed(file, node),
        "annotated_type" => {
            let parts = named_parts(node);
            annotations(file, &parts) + &print_type(file, *parts.last().expect("type"))
        }
        "wildcard" => {
            let parts = children(node);
            let kind = parts
                .iter()
                .map(|part| part.kind())
                .find(|kind| matches!(*kind, "extends" | "super"));
            let bound = parts.iter().rfind(|part| {
                part.is_named() && !is_comment(**part) && !is_annotation(**part) && part.kind() != "super"
            });
            let bounds = match (kind, bound) {
                (Some(kind), Some(bound)) => format!(" {kind} {}", print_type(file, *bound)),
                _ => String::new(),
            };
            format!("{}?{bounds}", annotations(file, &parts))
        }
        _ => compact(file, node),
    }
}

/// `erasedName`: the type without arguments; a type variable becomes its first bound, or `Object`.
pub fn erased_name(file: &SourceFile, node: Node, variables: &Variables) -> String {
    match node.kind() {
        "generic_type" => erased_name(file, named_parts(node)[0], variables),
        "array_type" => {
            let element = node.child_by_field_name("element").expect("element");
            format!(
                "{}{}",
                erased_name(file, element, variables),
                "[]".repeat(count(node.child_by_field_name("dimensions")))
            )
        }
        "annotated_type" => erased_name(file, *named_parts(node).last().expect("type"), variables),
        "scoped_type_identifier" => file.text_of(*named_parts(node).last().expect("name")).to_string(),
        "type_identifier" => {
            let name = file.text_of(node);
            match variables.get(name) {
                Some(bound) => {
                    let mut outer = variables.clone();
                    outer.remove(name);
                    bound.map_or_else(|| "Object".to_string(), |bound| erased_name(file, bound, &outer))
                }
                None => name.to_string(),
            }
        }
        _ => print_type(file, node),
    }
}

/// The variables a `type_parameters` node declares.
pub fn declared<'t>(file: &SourceFile, parameters: Option<Node<'t>>) -> Vec<(String, Option<Node<'t>>)> {
    let Some(parameters) = parameters else {
        return Vec::new();
    };
    named_parts(parameters)
        .into_iter()
        .filter(|parameter| parameter.kind() == "type_parameter")
        .filter_map(|parameter| {
            let parts = named_parts(parameter);
            let name = parts.iter().find(|part| part.kind() == "type_identifier")?;
            let bound = parts
                .iter()
                .find(|part| part.kind() == "type_bound")
                .and_then(|bound| named_parts(*bound).into_iter().next());
            Some((file.text_of(*name).to_string(), bound))
        })
        .collect()
}

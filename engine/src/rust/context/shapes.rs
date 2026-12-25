use crate::context::Shape;
use crate::engine::source::{SourceFile, named_children, walk};
use std::collections::HashSet;
use tree_sitter::Node;

const SKIPPED: &[&str] = &[
    "line_comment",
    "block_comment",
    "attribute_item",
    "inner_attribute_item",
];
const VIEWS: &[&str] = &[
    "clone",
    "as_ref",
    "as_mut",
    "as_str",
    "as_slice",
    "as_deref",
    "to_string",
    "to_owned",
];
const CONTAINERS: &[&str] = &[
    "Vec",
    "VecDeque",
    "HashMap",
    "BTreeMap",
    "HashSet",
    "BTreeSet",
    "BinaryHeap",
    "LinkedList",
    "String",
    "IndexMap",
    "IndexSet",
    "SmallVec",
];
const BUILDERS: &[&str] = &["new", "default", "from"];

pub fn container(name: &str) -> bool {
    CONTAINERS.contains(&name)
}

pub fn parameter_names<'f>(file: &'f SourceFile, item: Node) -> (Vec<&'f str>, bool) {
    let Some(list) = item.child_by_field_name("parameters") else {
        return (Vec::new(), true);
    };
    let mut plain = true;
    let names = named_children(list)
        .into_iter()
        .filter(|parameter| parameter.kind() == "parameter")
        .map(|parameter| {
            let pattern = parameter.child_by_field_name("pattern");
            let name = pattern.filter(|pattern| pattern.kind() == "identifier");
            plain &= name.is_some();
            name.map_or("", |name| file.text_of(name))
        })
        .collect();
    (names, plain)
}

fn statements(body: Node) -> Vec<Node> {
    named_children(body)
        .into_iter()
        .filter(|child| !SKIPPED.contains(&child.kind()) && child.kind() != "empty_statement")
        .map(|child| match child.kind() {
            "expression_statement" => child.named_child(0).unwrap_or(child),
            _ => child,
        })
        .collect()
}

fn peeled(node: Node) -> Node {
    match node.kind() {
        "return_expression" | "try_expression" | "await_expression" | "parenthesized_expression" => {
            node.named_child(0).map_or(node, peeled)
        }
        "reference_expression" => node.child_by_field_name("value").map_or(node, peeled),
        _ => node,
    }
}

fn own(node: Node) -> bool {
    match node.kind() {
        "self" => true,
        "field_expression" => node.child_by_field_name("value").is_some_and(own),
        _ => false,
    }
}

pub struct Signature<'s> {
    pub file: &'s SourceFile,
    pub parameters: &'s [&'s str],
    pub plain: bool,
    pub wrapped: Option<&'s HashSet<String>>,
}

impl Signature<'_> {
    pub fn arms(&self, body: Node) -> u32 {
        let mut count = 0;
        walk(body, |inner| count += u32::from(inner.kind() == "match_arm"));
        count
    }

    fn field(&self, value: Node) -> bool {
        value.kind() == "field_expression" && own(value)
    }

    fn view(&self, value: Node) -> bool {
        let Some(function) = value.child_by_field_name("function") else {
            return false;
        };
        let named = function
            .child_by_field_name("field")
            .map(|field| self.file.text_of(field));
        value.kind() == "call_expression"
            && named.is_some_and(|name| VIEWS.contains(&name))
            && function
                .child_by_field_name("value")
                .is_some_and(|object| self.field(object))
    }

    fn builds(&self, value: Node) -> bool {
        if value.kind() == "struct_expression" {
            return true;
        }
        let Some(function) = value.child_by_field_name("function") else {
            return false;
        };
        let written = self.file.text_of(function).split("::").map(str::trim);
        let path: Vec<&str> = written.filter(|part| !part.starts_with('<')).collect();
        let upper = |part: &str| part.starts_with(|letter: char| letter.is_ascii_uppercase());
        let last = path.last().copied().unwrap_or_default();
        let associated = path.len() > 1 && upper(path[path.len() - 2]);
        function.kind() != "field_expression" && (upper(last) || (associated && BUILDERS.contains(&last)))
    }

    fn hands_on(&self, value: Node) -> bool {
        if value.kind() != "call_expression" || !self.plain {
            return false;
        }
        let (Some(function), Some(arguments)) = (
            value.child_by_field_name("function"),
            value.child_by_field_name("arguments"),
        ) else {
            return false;
        };
        let function = match function.kind() {
            "generic_function" => function.child_by_field_name("function").unwrap_or(function),
            _ => function,
        };
        let reached = match function.kind() {
            "identifier" | "scoped_identifier" => true,
            "field_expression" => function.child_by_field_name("value").is_some_and(own),
            _ => false,
        };
        let passed: Vec<&str> = named_children(arguments)
            .into_iter()
            .map(|argument| self.file.text_of(argument))
            .collect();
        reached && passed == self.parameters
    }

    fn stores(&self, statement: Node) -> bool {
        let left = statement.child_by_field_name("left");
        let right = statement.child_by_field_name("right");
        statement.kind() == "assignment_expression"
            && self.parameters.len() == 1
            && left.is_some_and(|left| self.field(left))
            && right.is_some_and(|right| self.parameters.contains(&self.file.text_of(right)))
    }

    fn rewrapped<'t>(&self, value: Node<'t>) -> Node<'t> {
        let ok = value
            .child_by_field_name("function")
            .is_some_and(|name| self.file.text_of(name) == "Ok");
        let inner = value
            .child_by_field_name("arguments")
            .and_then(|list| list.named_child(0));
        match inner.filter(|inner| ok && inner.kind() == "try_expression") {
            Some(inner) => peeled(inner),
            None => value,
        }
    }

    fn delegates(&self, value: Node) -> bool {
        let object = value
            .child_by_field_name("function")
            .filter(|function| function.kind() == "field_expression")
            .and_then(|function| function.child_by_field_name("value"));
        let Some(object) = object.filter(|object| self.field(*object)) else {
            return false;
        };
        let field = object
            .child_by_field_name("field")
            .map_or("", |field| self.file.text_of(field));
        self.wrapped.is_some_and(|wrapped| wrapped.contains(field))
    }

    pub fn shape(&self, body: Node) -> Shape {
        match statements(body).as_slice() {
            [only] if self.stores(*only) => Shape::Accessor,
            [only] => {
                let value = self.rewrapped(peeled(*only));
                if self.delegates(value) || self.parameters.is_empty() && (self.field(value) || self.view(value)) {
                    Shape::Accessor
                } else if self.builds(value) {
                    Shape::Factory
                } else if self.hands_on(value) {
                    Shape::PassThrough
                } else {
                    Shape::Body
                }
            }
            [set, back] if self.stores(*set) && peeled(*back).kind() == "self" => Shape::Accessor,
            _ => Shape::Body,
        }
    }
}

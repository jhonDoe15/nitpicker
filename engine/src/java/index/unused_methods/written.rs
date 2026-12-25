use super::compiled::{CompiledCalls, INITIALIZER, Place};
use super::signature::Signature;
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::java::index::settle::binary_name;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const TYPES: [&str; 5] = [
    "class_declaration",
    "enum_declaration",
    "record_declaration",
    "interface_declaration",
    "annotation_type_declaration",
];
const NEVER_CONSTANT: [&str; 8] = [
    "method_invocation",
    "object_creation_expression",
    "array_access",
    "assignment_expression",
    "update_expression",
    "instanceof_expression",
    "null_literal",
    "switch_expression",
];

struct WrittenCall {
    arguments: Option<usize>,
    may_be_removed: bool,
}

#[derive(Default)]
pub struct WrittenCalls(HashMap<String, HashMap<Place, Vec<WrittenCall>>>);

impl WrittenCalls {
    pub fn read(file: &SourceFile, wanted: impl Fn(&str) -> bool) -> WrittenCalls {
        let mut found = WrittenCalls::default();
        let mut changing = HashMap::new();
        walk(file.tree.root_node(), |node| {
            let (name, arguments) = match node.kind() {
                "method_invocation" => {
                    let arguments = node.child_by_field_name("arguments").map_or(0, |list| count(list));
                    (node.child_by_field_name("name"), Some(arguments))
                }
                "method_reference" => (last_name(node), None),
                _ => return,
            };
            let Some(name) = name.map(|name| file.text_of(name)).filter(|name| wanted(name)) else {
                return;
            };
            let around = Around::of(file, node, &mut changing);
            let call = WrittenCall {
                arguments,
                may_be_removed: around.may_be_removed,
            };
            found
                .0
                .entry(name.to_string())
                .or_default()
                .entry(around.place)
                .or_default()
                .push(call);
        });
        found
    }

    pub fn names(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn may_call(&self, signature: &Signature, compiled: &CompiledCalls) -> bool {
        self.0.get(signature.name).into_iter().flatten().any(|(place, calls)| {
            let fitting: Vec<&WrittenCall> = calls.iter().filter(|call| call.fits(signature)).collect();
            let known = compiled.get(place).map_or(&[][..], Vec::as_slice);
            let is_known = |call: &&WrittenCall| {
                known
                    .iter()
                    .any(|found| found.name == signature.name && call.arguments.is_none_or(|count| found.takes(count)))
            };
            !fitting.iter().all(is_known) || (fitting.len() > 1 && fitting.iter().any(|call| call.may_be_removed))
        })
    }
}

impl WrittenCall {
    fn fits(&self, signature: &Signature) -> bool {
        let count = signature.parameters.len();
        let takes_more = signature.parameters.last().is_some_and(|last| last.ends_with("[]"));
        self.arguments
            .is_none_or(|arguments| arguments == count || (takes_more && arguments + 1 >= count))
    }
}

type ChangingNames = HashMap<usize, HashSet<String>>;

struct Around {
    place: Place,
    may_be_removed: bool,
}

impl Around {
    fn of(file: &SourceFile, call: Node, changing: &mut ChangingNames) -> Around {
        let mut may_be_removed = false;
        let mut at = call;
        while let Some(above) = parent(at) {
            if let Some(method) = declares(file, at) {
                return Around {
                    place: Place {
                        owner: owner(file, at),
                        method,
                    },
                    may_be_removed,
                };
            }
            may_be_removed |= condition(above, at).is_some_and(|condition| may_be_constant(file, condition, changing));
            at = above;
        }
        Around {
            place: Place {
                owner: String::new(),
                method: String::new(),
            },
            may_be_removed: true,
        }
    }
}

fn owner(file: &SourceFile, member: Node) -> String {
    let is_constant_body = std::iter::successors(parent(member), |node| parent(*node))
        .take_while(|node| !TYPES.contains(&node.kind()))
        .any(|node| node.kind() == "enum_constant");
    if is_constant_body {
        String::new()
    } else {
        binary_name(file, member)
    }
}

fn declares(file: &SourceFile, node: Node) -> Option<String> {
    let is_initializer = |node: Node| {
        node.kind() == "block"
            && parent(node).is_some_and(|above| matches!(above.kind(), "class_body" | "enum_body_declarations"))
    };
    match node.kind() {
        "method_declaration" => node
            .child_by_field_name("name")
            .map(|name| file.text_of(name).to_string()),
        "constructor_declaration"
        | "compact_constructor_declaration"
        | "static_initializer"
        | "field_declaration"
        | "constant_declaration"
        | "enum_constant" => Some(INITIALIZER.to_string()),
        _ => is_initializer(node).then(|| INITIALIZER.to_string()),
    }
}

fn condition<'t>(above: Node<'t>, inside: Node<'t>) -> Option<Node<'t>> {
    let condition = match above.kind() {
        "if_statement" | "while_statement" | "for_statement" | "do_statement" | "ternary_expression" => {
            above.child_by_field_name("condition")
        }
        "binary_expression" => {
            let operator = above.child_by_field_name("operator").map(|operator| operator.kind());
            above
                .child_by_field_name("left")
                .filter(|_| matches!(operator, Some("&&" | "||")))
        }
        _ => None,
    };
    condition.filter(|condition| condition.id() != inside.id())
}

fn may_be_constant(file: &SourceFile, condition: Node, changing: &mut ChangingNames) -> bool {
    let (mut is_plain, mut names) = (true, HashSet::new());
    let mut read = |node: Node| {
        is_plain &= !NEVER_CONSTANT.contains(&node.kind());
        let is_member = parent(node).is_some_and(|above| above.kind() == "field_access");
        if node.kind() == "identifier" && !is_member {
            names.insert(file.text_of(node).to_string());
        }
    };
    below(condition, &mut read);
    if !is_plain || names.is_empty() {
        return is_plain;
    }
    let around = std::iter::successors(Some(condition), |node| parent(*node));
    let method = around
        .into_iter()
        .find(|node| matches!(node.kind(), "method_declaration" | "constructor_declaration"));
    method.is_none_or(|method| {
        names.is_disjoint(
            changing
                .entry(method.id())
                .or_insert_with(|| changing_names(file, method)),
        )
    })
}

fn changing_names(file: &SourceFile, method: Node) -> HashSet<String> {
    let mut found = HashSet::new();
    below(method, &mut |node| {
        let is_changing = match node.kind() {
            "formal_parameter" | "catch_formal_parameter" | "enhanced_for_statement" => true,
            "variable_declarator" => parent(node).is_some_and(|declaration| {
                declaration.kind() == "local_variable_declaration" && !is_final(file, declaration)
            }),
            _ => false,
        };
        if is_changing {
            found.extend(
                node.child_by_field_name("name")
                    .map(|name| file.text_of(name).to_string()),
            );
        }
    });
    found
}

fn is_final(file: &SourceFile, declaration: Node) -> bool {
    let modifiers = declaration.named_child(0).filter(|found| found.kind() == "modifiers");
    modifiers.is_some_and(|modifiers| file.text_of(modifiers).split_whitespace().any(|word| word == "final"))
}

fn below<'t>(node: Node<'t>, visit: &mut impl FnMut(Node<'t>)) {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        visit(node);
        pending.extend(named_children(node));
    }
}

fn count(arguments: Node) -> usize {
    code_children(arguments).len()
}

fn last_name(reference: Node) -> Option<Node> {
    let last = reference.named_child(reference.named_child_count().checked_sub(1)? as u32)?;
    (last.kind() == "identifier").then_some(last)
}

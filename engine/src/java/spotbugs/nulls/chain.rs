//! A dereference an `if` / `else if` chain already excludes: the conditions on the way to it cannot all hold while
//! the value is null, as long as each stable test (a null comparison, a boolean variable, a record accessor the
//! record does not declare itself, a `has...()` of a class outside the run's sources and the JDK) keeps its answer
//! from one condition to the next.
use super::super::Context;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::{Type, flag};
use tree_sitter::Node;

const MOST_ATOMS: usize = 10;

struct Chain<'c, 'a> {
    context: &'c Context<'a>,
    atoms: Vec<String>,
}

fn operator<'a>(context: &'a Context, node: Node) -> &'a str {
    node.child_by_field_name("operator")
        .map(|operator| context.text(operator))
        .unwrap_or_default()
}

/// The `if` statements of the chain that leads to `at`, each with whether its condition holds there.
fn links(at: Node) -> Vec<(Node, bool)> {
    let mut found = Vec::new();
    let mut inner = at;
    while let Some(around) = parent(inner) {
        if around.kind() == "if_statement" {
            let arm = |field: &str| {
                around
                    .child_by_field_name(field)
                    .is_some_and(|arm| arm.id() == inner.id())
            };
            let held = arm("consequence");
            if held || arm("alternative") {
                if found.is_empty() || inner.kind() == "if_statement" {
                    found.push((around, held));
                } else {
                    break;
                }
            }
        } else if matches!(around.kind(), "method_declaration" | "lambda_expression" | "class_body") {
            break;
        }
        inner = around;
    }
    found
}

/// Whether a name is a local variable or parameter that nothing in `scope` assigns.
pub(super) fn kept(context: &Context, name: Node, scope: Node) -> bool {
    let text = context.text(name);
    if !matches!(context.resolver.binding(name, text), Some(Binding::Local(_))) {
        return false;
    }
    !assigned(context, text, scope)
}

/// Whether anything in `scope` assigns a variable of this name.
pub(super) fn assigned(context: &Context, text: &str, scope: Node) -> bool {
    let mut assigned = false;
    walk(scope, |part| {
        let target = match part.kind() {
            "assignment_expression" => part.child_by_field_name("left"),
            "update_expression" => part.named_child(0),
            _ => None,
        };
        assigned |= target.is_some_and(|target| context.text(unwrap(target)) == text);
    });
    assigned
}

/// Whether a call without arguments gives the same answer twice in a row.
fn stable(context: &Context, call: Node, scope: Node) -> bool {
    let bare = call
        .child_by_field_name("arguments")
        .is_some_and(|list| list.named_child_count() == 0);
    let receiver = call.child_by_field_name("object").map(unwrap);
    let fixed = receiver.is_some_and(|receiver| receiver.kind() == "identifier" && kept(context, receiver, scope));
    let Some(resolved) = context.resolver.resolve_call(call).filter(|_| bare && fixed) else {
        return false;
    };
    let Some(name) = call.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    let index = context.resolver.index;
    let generated = name
        .strip_prefix("has")
        .is_some_and(|rest| rest.starts_with(char::is_uppercase))
        && !index.from_source(&resolved.declaring)
        && !resolved.declaring.starts_with("java.");
    let accessor = index.get(&resolved.declaring).is_some_and(|class| {
        let component = class
            .fields
            .iter()
            .any(|field| field.name == name && field.flags & flag::STATIC == 0);
        // The index lists a written accessor next to the one the record gets by itself.
        let written = class
            .methods
            .iter()
            .filter(|method| method.name == name && method.parameters.is_empty())
            .count()
            > 1;
        class.superclass.as_deref() == Some("java.lang.Record") && component && !written
    });
    generated || accessor
}

impl Chain<'_, '_> {
    fn atom(&mut self, text: String) -> usize {
        self.atoms.iter().position(|known| *known == text).unwrap_or_else(|| {
            self.atoms.push(text);
            self.atoms.len() - 1
        })
    }

    /// The condition over its atoms under one assignment of them, `None` for one that is not stable.
    fn value(&mut self, node: Node, scope: Node, bits: u32) -> Option<bool> {
        let context = self.context;
        let node = unwrap(node);
        let read = |atom: usize| atom < MOST_ATOMS && bits & 1 << atom != 0;
        match node.kind() {
            "unary_expression" if operator(context, node) == "!" => {
                Some(!self.value(node.child_by_field_name("operand")?, scope, bits)?)
            }
            "binary_expression" => {
                let (left, right) = (node.child_by_field_name("left")?, node.child_by_field_name("right")?);
                match operator(context, node) {
                    "&&" => Some(self.value(left, scope, bits)? & self.value(right, scope, bits)?),
                    "||" => Some(self.value(left, scope, bits)? | self.value(right, scope, bits)?),
                    compared @ ("==" | "!=") => {
                        let tested = match (unwrap(left).kind(), unwrap(right).kind()) {
                            ("null_literal", _) => unwrap(right),
                            (_, "null_literal") => unwrap(left),
                            _ => return None,
                        };
                        if tested.kind() != "identifier" || !kept(context, tested, scope) {
                            return None;
                        }
                        let atom = self.atom(format!("{} == null", context.text(tested)));
                        Some(read(atom) == (compared == "=="))
                    }
                    _ => None,
                }
            }
            "identifier"
                if kept(context, node, scope)
                    && matches!(context.resolver.type_of(node), Some(Type::Primitive("boolean"))) =>
            {
                let atom = self.atom(context.text(node).to_string());
                Some(read(atom))
            }
            "method_invocation" if stable(context, node, scope) => {
                let text = children(node).into_iter().map(|part| context.text(part)).collect();
                let atom = self.atom(text);
                Some(read(atom))
            }
            _ => None,
        }
    }
}

/// Whether the chain around `at` rules out that the local or parameter `name` is null there.
pub fn excluded(context: &Context, at: Node, name: &str) -> bool {
    let links = links(at);
    let Some(&(outermost, _)) = links.last() else {
        return false;
    };
    let mut chain = Chain {
        context,
        atoms: Vec::new(),
    };
    let null = chain.atom(format!("{name} == null"));
    let tests: Vec<(Node, bool)> = links
        .iter()
        .filter_map(|(link, held)| {
            Some((
                named_children(link.child_by_field_name("condition")?)
                    .into_iter()
                    .next()?,
                *held,
            ))
        })
        .collect();
    let mut tested = false;
    walk(outermost, |part| {
        if part.kind() == "identifier" && context.text(part) == name && !tested {
            tested = kept(context, part, outermost);
        }
    });
    if !tested || tests.len() != links.len() {
        return false;
    }
    let mut possible = false;
    for bits in 0..1u32 << MOST_ATOMS {
        if bits & 1 << null == 0 {
            continue;
        }
        let mut all = true;
        for (test, held) in &tests {
            let Some(value) = chain.value(*test, outermost, bits) else {
                return false;
            };
            all &= value == *held;
        }
        possible |= all;
    }
    !possible && chain.atoms.len() <= MOST_ATOMS
}

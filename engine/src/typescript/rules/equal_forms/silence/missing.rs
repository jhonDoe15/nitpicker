//! Whether the type of a value hides that it can be missing: an element read, an assertion, a declaration that promises
//! a value it does not give, or a name that was given one of these.
use super::Reader;
use crate::typescript::rules::equal_forms::Facts;
use crate::typescript::rules::equal_forms::conditions::is_promised_field;
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

/// `let first!: Line` or `let first: Line`, which other functions can read before it is written.
fn starts_empty(declarator: Node) -> bool {
    let Some(declaration) = declarator.parent().filter(|_| declarator.is("VariableDeclarator")) else { return false };
    let is_filled_by_loop = declaration.parent().is_some_and(|outer| {
        matches!(outer.kind(), "ForOfStatement" | "ForInStatement") && outer.node("left") == Some(declaration)
    });
    declarator.node("init").is_none() && !is_filled_by_loop && !declaration.flag("declare")
}

/// `[first] = list`, `{ 0: first } = list` and `{ [key]: first } = table` read an element.
fn takes_element(name: Node) -> bool {
    name.parent().is_some_and(|parent| match parent.kind() {
        "ArrayPattern" => true,
        "Property" => parent.flag("computed") || parent.node("key").is_some_and(|key| !key.is("Identifier")),
        _ => false,
    })
}

/// Follows a value through the names of the file. Each name is looked at once.
struct Hidden<'a> {
    facts: Facts<'a>,
    seen: HashSet<u32>,
    fields: HashSet<String>,
}

impl<'a> Hidden<'a> {
    fn is_any(&mut self, node: Node<'a>, keys: &[&str]) -> bool {
        keys.iter().filter_map(|key| node.node(key)).any(|part| self.is_in(part))
    }

    fn is_in(&mut self, node: Node<'a>) -> bool {
        match node.kind() {
            "Identifier" => self.is_in_name(node),
            "MemberExpression" => {
                node.flag("computed") || is_promised_field(self.facts, node) || self.is_in_field(node)
            }
            "CallExpression" => node.node("callee").is_some_and(|callee| callee.is("Identifier")),
            "TSNonNullExpression" | "TSAsExpression" | "TSTypeAssertion" => true,
            "LogicalExpression" if node.text("operator").as_deref() == Some("&&") => {
                self.is_any(node, &["left", "right"])
            }
            "LogicalExpression" | "AssignmentExpression" => self.is_any(node, &["right"]),
            "ConditionalExpression" => self.is_any(node, &["consequent", "alternate"]),
            "TSSatisfiesExpression" | "ChainExpression" => self.is_any(node, &["expression"]),
            "AwaitExpression" => self.is_any(node, &["argument"]),
            "SequenceExpression" => node.nodes("expressions").last().is_some_and(|last| self.is_in(*last)),
            _ => false,
        }
    }

    fn is_in_name(&mut self, name: Node<'a>) -> bool {
        let facts = self.facts;
        let Some(symbol) = variable_of(facts.scopes, name) else { return false };
        let definitions = facts.scopes.defs(symbol);
        if !definitions.first().is_some_and(|definition| self.seen.insert(definition.name.start())) {
            return false;
        }
        definitions.iter().any(|definition| self.is_in_start(definition.name, definition.node))
            || facts.scopes.references(symbol).iter().filter(|reference| reference.write).any(|reference| {
                let assignment = reference.identifier.parent().filter(|parent| parent.is("AssignmentExpression"));
                takes_element(reference.identifier)
                    || assignment.is_some_and(|assignment| self.is_any(assignment, &["right"]))
            })
    }

    /// Whether the file gives a field of this name such a value.
    fn is_in_field(&mut self, member: Node<'a>) -> bool {
        let Some(name) = member_name(member).filter(|name| self.fields.insert(name.clone())) else { return false };
        self.facts.values_of_field(member, &name).into_iter().any(|value| self.is_in(value))
    }

    fn is_in_start(&mut self, name: Node<'a>, declared: Node<'a>) -> bool {
        let default = name.parent().filter(|parent| parent.is("AssignmentPattern"));
        takes_element(name)
            || starts_empty(declared)
            || self.is_any(declared, &["init"])
            || default.is_some_and(|default| self.is_any(default, &["right"]))
    }
}

pub fn hides_missing(facts: Facts, node: Node) -> bool {
    Hidden { facts, seen: HashSet::new(), fields: HashSet::new() }.is_in(node)
}

fn is_optional_chain(node: Node) -> bool {
    std::iter::successors(Some(node), |current| current.node("object").or_else(|| current.node("callee")))
        .any(|link| link.flag("optional"))
}

impl<'a> Reader<'a> {
    /// Whether an object is worked out silently and is there.
    pub(super) fn is_there(&self, object: Node<'a>) -> bool {
        self.reads(object) && (self.may_throw || !(hides_missing(self.facts, object) || is_optional_chain(object)))
    }

    /// The same for the object of a member read or a method call, which `?.` lets be missing.
    pub(super) fn is_present(&self, member: Node<'a>, object: Node<'a>) -> bool {
        if member.flag("optional") { self.reads(object) } else { self.is_there(object) }
    }
}

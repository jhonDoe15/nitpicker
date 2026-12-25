//! FindOverridableMethodCall rebuilt from what SpotBugs 4.9.8 reports on test code. A target is overridable when it
//! is not static, private or final, its declaring class is not final, and that class is the class itself or one it
//! extends (`Object` included). A finding is made once per target (name and erased parameters) and method, on the
//! line of the first call; the SARIF place is the target, named with its class unless that is the calling class.
//! - MC_OVERRIDABLE_METHOD_CALL_IN_CONSTRUCTOR is always priority 3, which `-medium` hides. The engine does not
//!   work it out (`CONSTRUCTOR` only keeps the pattern off SpotBugs).
//! - MC_OVERRIDABLE_METHOD_CALL_IN_CLONE (priority 2): in a `clone()` with no parameters, a call without arguments
//!   on the copy `super.clone()` returned once it is cast (`(T) super.clone()`, a local that holds one, an
//!   `instanceof` binding). Calls on `this`, on other objects and on the copy before a cast are not reported, nor
//!   is a call that passes the copy on or one that takes arguments.
//! - MC_OVERRIDABLE_METHOD_CALL_IN_READ_OBJECT (priority 2): in a private `readObject(ObjectInputStream)`, a call
//!   on any object, with any arguments. A call of a private or final method of the class itself on `this` is
//!   followed (and so on, each method once): its targets are reported on the line of that first call.
//! Known gap: SpotBugs also sees the calls of a lambda body in these methods; the engine does not.
use super::super::dumb::found::{Findings, Found};
use super::super::idioms::{Compiled, called};
use super::super::taint::lines;
use super::super::{Context, names};
use super::in_order;
use crate::engine::source::{children, named_children};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::Call;
use crate::java::types::model::flag;
use std::collections::HashSet;
use tree_sitter::Node;

pub const CONSTRUCTOR: &str = "MC_OVERRIDABLE_METHOD_CALL_IN_CONSTRUCTOR";
pub const CLONE: &str = "MC_OVERRIDABLE_METHOD_CALL_IN_CLONE";
pub const READ_OBJECT: &str = "MC_OVERRIDABLE_METHOD_CALL_IN_READ_OBJECT";

fn overridable(context: &Context, own: &str, call: &Call) -> bool {
    let index = context.resolver.index;
    let open_class = index
        .get(&call.declaring)
        .is_none_or(|info| info.flags & flag::FINAL == 0);
    !call.method.is_static
        && !call.method.is_private
        && call.method.flags & flag::FINAL == 0
        && open_class
        && index.is_subtype(own, &call.declaring)
}

fn on_this(call: Node) -> bool {
    !children(call).iter().any(|part| part.kind() == "super")
        && call
            .child_by_field_name("object")
            .is_none_or(|object| object.kind() == "this")
}

fn parameters(member: Node) -> Vec<Node> {
    member
        .child_by_field_name("parameters")
        .map(|list| {
            named_children(list)
                .into_iter()
                .filter(|part| part.kind() == "formal_parameter" || part.kind() == "spread_parameter")
                .collect()
        })
        .unwrap_or_default()
}

fn named<'a>(context: &Context, member: Node<'a>, name: &str) -> bool {
    member.kind() == "method_declaration"
        && member
            .child_by_field_name("name")
            .is_some_and(|found| context.text(found) == name)
        && !has_modifier(member, "static")
}

fn read_object(context: &Context, member: Node) -> bool {
    let listed = parameters(member);
    let [only] = listed.as_slice() else { return false };
    named(context, member, "readObject")
        && has_modifier(member, "private")
        && member
            .child_by_field_name("type")
            .is_some_and(|kind| kind.kind() == "void_type")
        && only
            .child_by_field_name("type")
            .is_some_and(|kind| context.text(kind).ends_with("ObjectInputStream"))
}

/// The tail of what javac writes for a target: its erased signature without the class.
fn signature(shown: &str) -> &str {
    let open = shown.find('(').unwrap_or(shown.len());
    &shown[shown[..open].rfind('.').map_or(0, |dot| dot + 1)..]
}

struct Site<'a, 'b> {
    context: &'b Context<'a>,
    own: &'b str,
    binary: &'b str,
    package: &'b str,
    label: &'b str,
    pattern: &'static str,
    found: Findings<'a>,
}

impl<'a> Site<'a, '_> {
    fn add(&mut self, node: Node<'a>, call: &Call) {
        let shown = called(
            self.context,
            &call.declaring,
            &call.method.name,
            &call.method.parameters,
        );
        let message = match self.pattern {
            CLONE => format!(
                "Overridable method {} is called from method clone() in class {}.",
                signature(&shown),
                self.binary
            ),
            _ => format!("Overridable method {} is called from readObject.", signature(&shown)),
        };
        let own_class = shown.strip_prefix(&format!("{}.", self.binary));
        let named = own_class
            .or_else(|| {
                shown
                    .strip_prefix(&format!("{}.", self.package))
                    .filter(|_| !self.package.is_empty())
            })
            .unwrap_or(&shown);
        let place = format!("function:{shown}|{}@{named}", self.package);
        let arguments = vec![self.label.to_string(), shown.clone()];
        self.found.add(Found {
            pattern: self.pattern,
            node,
            line: lines::line(self.context, node),
            priority: 2,
            message,
            place: Some(place),
            arguments,
        });
    }

    /// The targets of a method and of the private or final methods of its class it calls on `this`, each reported on
    /// the line of the call `at` that led to them (the first one, for a target met again).
    fn read(
        &mut self,
        methods: &[Compiled<'a>],
        method: &Compiled<'a>,
        at: Option<Node<'a>>,
        visited: &mut HashSet<String>,
    ) {
        if !visited.insert(method.label.clone()) {
            return;
        }
        for node in in_order(&method.nodes)
            .into_iter()
            .filter(|node| node.kind() == "method_invocation")
        {
            let Some(call) = self.context.resolver.resolve_call(node) else {
                continue;
            };
            let reported = at.unwrap_or(node);
            if overridable(self.context, self.own, &call) {
                if !children(node).iter().any(|part| part.kind() == "super") {
                    self.add(reported, &call);
                }
            } else if on_this(node)
                && !call.method.is_static
                && call.declaring == self.own
                && (call.method.is_private || call.method.flags & flag::FINAL != 0)
            {
                let label = called(
                    self.context,
                    &call.declaring,
                    &call.method.name,
                    &call.method.parameters,
                );
                if let Some(helper) = methods.iter().find(|other| !other.lambda && other.label == label) {
                    self.read(methods, helper, Some(reported), visited);
                }
            }
        }
    }
}

/// The locals that hold the copy `super.clone()` returned: as it came, and after a cast or an `instanceof` test.
#[derive(Default)]
struct Copies {
    plain: HashSet<String>,
    cast: HashSet<String>,
}

impl Copies {
    /// What an expression is of the copy: `Some(false)` the copy as `super.clone()` returned it, `Some(true)` after
    /// a cast, `None` something else.
    fn state(&self, context: &Context, expression: Node) -> Option<bool> {
        match expression.kind() {
            "method_invocation" => {
                let calls = children(expression).iter().any(|part| part.kind() == "super")
                    && expression
                        .child_by_field_name("name")
                        .is_some_and(|name| context.text(name) == "clone")
                    && expression
                        .child_by_field_name("arguments")
                        .is_none_or(|arguments| named_children(arguments).is_empty());
                calls.then_some(false)
            }
            "cast_expression" => expression
                .child_by_field_name("value")
                .and_then(|value| self.state(context, value))
                .map(|_| true),
            "parenthesized_expression" => named_children(expression)
                .first()
                .and_then(|inner| self.state(context, *inner)),
            "identifier" => {
                let name = context.text(expression);
                self.cast
                    .contains(name)
                    .then_some(true)
                    .or_else(|| self.plain.contains(name).then_some(false))
            }
            _ => None,
        }
    }

    /// The locals that get the copy, wherever in the method they get it.
    fn of(context: &Context, method: &Compiled) -> Self {
        let mut copies = Self::default();
        for node in &method.nodes {
            let (name, value, tested) = match node.kind() {
                "variable_declarator" => (
                    node.child_by_field_name("name"),
                    node.child_by_field_name("value"),
                    false,
                ),
                "assignment_expression" => (
                    node.child_by_field_name("left")
                        .filter(|left| left.kind() == "identifier"),
                    node.child_by_field_name("right"),
                    false,
                ),
                "instanceof_expression" => (node.child_by_field_name("name"), node.child_by_field_name("left"), true),
                _ => continue,
            };
            let (Some(name), Some(value)) = (name, value) else {
                continue;
            };
            let Some(state) = copies.state(context, value) else {
                continue;
            };
            let held = if state || tested {
                &mut copies.cast
            } else {
                &mut copies.plain
            };
            held.insert(context.text(name).to_string());
        }
        copies
    }
}

pub fn check<'a>(context: &Context<'a>, own: &str, methods: &[Compiled<'a>]) {
    if !context.wants(&[CLONE, READ_OBJECT]) {
        return;
    }
    let binary = names::binary(context, own);
    let package = names::package_of(&binary).to_string();
    for method in methods
        .iter()
        .filter(|method| !method.lambda && method.member.kind() == "method_declaration")
    {
        let pattern = if named(context, method.member, "clone") && parameters(method.member).is_empty() {
            CLONE
        } else if read_object(context, method.member) {
            READ_OBJECT
        } else {
            continue;
        };
        if !context.wants(&[pattern]) {
            continue;
        }
        let mut site = Site {
            context,
            own,
            binary: &binary,
            package: &package,
            label: &method.label,
            pattern,
            found: Findings::default(),
        };
        if pattern == READ_OBJECT {
            site.read(methods, method, None, &mut HashSet::new());
        } else {
            let copies = Copies::of(context, method);
            for node in in_order(&method.nodes)
                .into_iter()
                .filter(|node| node.kind() == "method_invocation")
            {
                let on_copy = node
                    .child_by_field_name("object")
                    .is_some_and(|object| copies.state(context, object) == Some(true));
                let Some(call) = Some(node)
                    .filter(|_| on_copy)
                    .and_then(|node| context.resolver.resolve_call(node))
                else {
                    continue;
                };
                if call.method.parameters.is_empty() && overridable(context, own, &call) {
                    site.add(node, &call);
                }
            }
        }
        site.found.report(context, &method.label);
    }
}

//! Where and in what order SpotBugs meets the stores into a field. It reads a class's constructors and static
//! initializer before its other methods, those in the order javac writes them, and the methods javac makes of
//! lambdas last. Field initializers and initializer blocks run inside every constructor that does not start with
//! `this(...)`, so they count from the first of those.
use super::super::Context;
use super::super::classes::lines;
use crate::engine::source::{children, parent};
use crate::java::helpers::has_modifier;
use crate::java::types::scope::enclosing_types;
use std::collections::HashMap;
use tree_sitter::Node;

const BODIES: &[&str] = &[
    "class_body",
    "interface_body",
    "enum_body",
    "enum_body_declarations",
    "annotation_type_body",
];

/// What part of its class a store sits in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Phase {
    Construct,
    StaticInit,
    Method,
    Lambda,
}

/// How SpotBugs orders the stores of one class: phase, constructor, initializer before body, place in the file.
pub type Order = (Phase, usize, u8, usize);

/// Where an access sits in the class file, for patterns that meet a class's methods in the order javac writes them:
/// lambdas after everything else, then the place of the method; field initializers count from the first
/// constructor that runs them (a class without one gets javac's, which comes first).
pub type Code = (bool, usize, u8, usize);

pub fn code(node: Node, known: &mut Constructors) -> Code {
    let Some((member, lambda)) = member_of(node) else {
        return (true, usize::MAX, 0, node.start_byte());
    };
    let at = node.start_byte();
    if lambda {
        return (true, 0, 0, at);
    }
    let Some(body) = parent(member) else {
        return (false, member.start_byte(), 1, at);
    };
    let body = if body.kind() == "enum_body_declarations" {
        parent(body).unwrap_or(body)
    } else {
        body
    };
    let is_static = body.kind() == "interface_body"
        || has_modifier(member, "static")
        || matches!(
            member.kind(),
            "static_initializer" | "enum_constant" | "constant_declaration"
        );
    match member.kind() {
        "field_declaration" | "block" if !is_static => {
            let (all, first) = constructors(body, known);
            let start = all
                .get(*first)
                .and_then(|id| {
                    super::super::place::members(body)
                        .into_iter()
                        .find(|part| part.id() == *id)
                })
                .map_or(0, |constructor| constructor.start_byte());
            (false, start, 0, at)
        }
        "field_declaration" | "static_initializer" | "enum_constant" | "constant_declaration" => {
            (false, usize::MAX, 0, at)
        }
        _ => (false, member.start_byte(), 1, at),
    }
}

/// Whether a load is the value of `this.f = this.f` (or `f = f`) for the same field.
pub fn copies_itself(context: &Context, load: Node) -> bool {
    let mut value = load;
    let Some(mut above) = parent(load) else {
        return false;
    };
    while above.kind() == "parenthesized_expression" {
        value = above;
        let Some(next) = parent(above) else {
            return false;
        };
        above = next;
    }
    let plain = above.kind() == "assignment_expression"
        && above
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=");
    let right = above
        .child_by_field_name("right")
        .is_some_and(|right| right.id() == value.id());
    let Some(left) = above.child_by_field_name("left").filter(|_| plain && right) else {
        return false;
    };
    let left = crate::java::types::expr::unwrap(left);
    let on_this = |side: Node| {
        side.kind() == "identifier"
            || side
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "this")
    };
    let key = |side: Node| super::super::fields::field_key(context, side);
    on_this(left) && on_this(load) && key(left).is_some() && key(left) == key(load)
}

/// Whether a store is `this.f = this.f` (or `f = f`) for the same field.
pub fn self_assigns(context: &Context, assignment: Node) -> bool {
    let plain = assignment.kind() == "assignment_expression"
        && assignment
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=");
    let (Some(left), Some(right)) = (
        assignment.child_by_field_name("left"),
        assignment.child_by_field_name("right"),
    ) else {
        return false;
    };
    if !plain {
        return false;
    }
    let (left, right) = (
        crate::java::types::expr::unwrap(left),
        crate::java::types::expr::unwrap(right),
    );
    let on_this = |side: Node| {
        side.kind() == "identifier"
            || side
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "this")
    };
    let key = |side: Node| super::super::fields::field_key(context, side);
    on_this(left) && on_this(right) && key(left).is_some() && key(left) == key(right)
}

/// Whether a store is a double assignment of the same field, `f = f = expr` (or `this.f = this.f = expr`).
pub fn double_assigns(context: &Context, assignment: Node) -> bool {
    let plain = |node: Node| {
        node.kind() == "assignment_expression"
            && node
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "=")
    };
    if !plain(assignment) {
        return false;
    }
    let (Some(left), Some(right)) = (
        assignment.child_by_field_name("left"),
        assignment.child_by_field_name("right"),
    ) else {
        return false;
    };
    let inner = crate::java::types::expr::unwrap(right);
    if !plain(inner) {
        return false;
    }
    let Some(inner_left) = inner.child_by_field_name("left") else {
        return false;
    };
    let (left, inner_left) = (
        crate::java::types::expr::unwrap(left),
        crate::java::types::expr::unwrap(inner_left),
    );
    let key = |side: Node| super::super::fields::field_key(context, side);
    let same_receiver = match (left.kind(), inner_left.kind()) {
        ("identifier", "identifier") => true,
        ("identifier", "field_access") => inner_left
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "this"),
        ("field_access", "identifier") => left
            .child_by_field_name("object")
            .is_some_and(|object| object.kind() == "this"),
        ("field_access", "field_access") => {
            let (Some(a), Some(b)) = (
                left.child_by_field_name("object"),
                inner_left.child_by_field_name("object"),
            ) else {
                return false;
            };
            context.text(crate::java::types::expr::unwrap(a))
                == context.text(crate::java::types::expr::unwrap(b))
        }
        _ => false,
    };
    same_receiver && key(left).is_some() && key(left) == key(inner_left)
}

/// The member of a class body that holds a node, and whether a lambda lies in between.
fn member_of(node: Node) -> Option<(Node, bool)> {
    let mut lambda = false;
    let mut current = node;
    loop {
        let above = parent(current)?;
        if BODIES.contains(&above.kind()) {
            return Some((current, lambda));
        }
        lambda |= current.kind() == "lambda_expression";
        current = above;
    }
}

fn delegating(constructor: Node) -> bool {
    constructor.kind() == "constructor_declaration" && lines::delegates(constructor)
}

/// For each class body met so far, where its constructors start and the place of the first one that does not
/// start with `this(...)`.
pub type Constructors = HashMap<usize, (Vec<usize>, usize)>;

fn constructors<'c>(body: Node, known: &'c mut Constructors) -> &'c (Vec<usize>, usize) {
    known.entry(body.id()).or_insert_with(|| {
        let all: Vec<Node> = super::super::place::members(body)
            .into_iter()
            .filter(|part| {
                matches!(
                    part.kind(),
                    "constructor_declaration" | "compact_constructor_declaration"
                )
            })
            .collect();
        let first = all
            .iter()
            .position(|constructor| !delegating(*constructor))
            .unwrap_or(0);
        (
            all.iter().map(|constructor| constructor.id()).collect(),
            first,
        )
    })
}

/// The order of a store in its class.
pub fn order(node: Node, known: &mut Constructors) -> Option<Order> {
    let (member, lambda) = member_of(node)?;
    let at = node.start_byte();
    if lambda {
        return Some((Phase::Lambda, 0, 0, at));
    }
    let body = parent(member)?;
    let body = if body.kind() == "enum_body_declarations" {
        parent(body)?
    } else {
        body
    };
    let in_interface = body.kind() == "interface_body";
    Some(match member.kind() {
        "constructor_declaration" | "compact_constructor_declaration" => {
            let place = constructors(body, known)
                .0
                .iter()
                .position(|id| *id == member.id())
                .unwrap_or(0);
            (Phase::Construct, place, 1, at)
        }
        "field_declaration" | "constant_declaration"
            if in_interface
                || has_modifier(member, "static")
                || member.kind() == "constant_declaration" =>
        {
            (Phase::StaticInit, 0, 0, at)
        }
        "static_initializer" | "enum_constant" => (Phase::StaticInit, 0, 0, at),
        "field_declaration" | "block" => (Phase::Construct, constructors(body, known).1, 0, at),
        _ => (Phase::Method, 0, 0, at),
    })
}

/// Whether a store sits, outside any lambda, in a method named `init` or `initialize`.
pub fn setup(context: &Context, node: Node) -> bool {
    member_of(node).is_some_and(|(member, lambda)| {
        let name = member
            .child_by_field_name("name")
            .map(|name| context.text(name));
        !lambda
            && member.kind() == "method_declaration"
            && matches!(name, Some("init" | "initialize"))
    })
}

/// The class a store is written in.
pub fn writer(context: &Context, node: Node) -> Option<String> {
    enclosing_types(context.resolver.scope, node)
        .into_iter()
        .next()
}

/// Whether a node is a statement of its own: a `switch` written as a statement, `this(...)` or `super(...)`, an
/// enum constant, or a node whose kind says so.
fn statement(node: Node, above: Node) -> bool {
    let switch = node.kind() == "switch_expression"
        && matches!(
            above.kind(),
            "block" | "constructor_body" | "switch_block_statement_group" | "switch_rule"
        );
    switch
        || matches!(
            node.kind(),
            "variable_declarator"
                | "local_variable_declaration"
                | "explicit_constructor_invocation"
                | "enum_constant"
        )
        || node.kind().ends_with("_statement")
}

/// The code that holds a field access and starts a line entry of its own: a statement, a lambda's body or a field
/// initializer.
fn scope_of(node: Node) -> Node {
    let mut current = node;
    while let Some(above) = parent(current) {
        let lambda_body = above.kind() == "lambda_expression"
            && above
                .child_by_field_name("body")
                .is_some_and(|body| body.id() == current.id());
        if lambda_body || statement(current, above) {
            return current;
        }
        current = above;
    }
    current
}

/// The call of `scope` javac invokes last before the byte `upto`: its line entry is the one code there gets.
fn last_call(scope: Node, upto: usize) -> Option<Node> {
    let mut found: Option<Node> = None;
    let mut stack = vec![scope];
    while let Some(node) = stack.pop() {
        if node.start_byte() >= upto
            || (node.id() != scope.id()
                && matches!(node.kind(), "lambda_expression" | "class_body"))
        {
            continue;
        }
        if node.kind() == "method_invocation"
            && node.end_byte() <= upto
            && found.is_none_or(|best| node.end_byte() > best.end_byte())
        {
            found = Some(node);
        }
        stack.extend(children(node));
    }
    found
}

/// The line javac gives the instruction that loads or stores a field: the last call made before it in the
/// statement, else where the statement starts. A store comes after its value, a load where it is written.
pub fn line(context: &Context, access: Node, store: bool) -> usize {
    let scope = scope_of(access);
    let upto = if store {
        access.end_byte()
    } else {
        access.start_byte()
    };
    if let Some(arguments) =
        last_call(scope, upto).and_then(|call| call.child_by_field_name("arguments"))
    {
        return context.line(arguments);
    }
    match scope.kind() {
        "variable_declarator"
            if parent(scope)
                .is_some_and(|holder| holder.kind() != "local_variable_declaration") =>
        {
            scope
                .child_by_field_name("name")
                .map_or_else(|| context.line(scope), |name| context.line(name))
        }
        "expression_statement" | "local_variable_declaration" => {
            lines::statement_start(context, scope).unwrap_or_else(|| context.line(scope))
        }
        _ => context.line(scope),
    }
}

/// Whether a stored value is an array known to have no elements: `{}`, `new T[0]` or `new T[] {}`.
pub fn empty_array(context: &Context, value: Node) -> bool {
    let value = crate::java::types::expr::unwrap(value);
    match value.kind() {
        "array_initializer" => children(value)
            .iter()
            .all(|part| !part.is_named() || part.kind().ends_with("comment")),
        "array_creation_expression" => {
            let sized: Vec<Node> = children(value)
                .into_iter()
                .filter(|part| part.kind() == "dimensions_expr")
                .collect();
            match value.child_by_field_name("value") {
                Some(initializer) => empty_array(context, initializer),
                None => sized
                    .first()
                    .and_then(|first| first.named_child(0))
                    .is_some_and(|size| context.text(size) == "0"),
            }
        }
        _ => false,
    }
}

/// Classes whose instances SpotBugs counts as a mutable collection when a static field is set to one (measured:
/// a class that extends one of them counts too, `Vector`, `PriorityQueue`, `ArrayDeque`, the concurrent and the
/// weak collections do not).
const MUTABLE_COLLECTIONS: &[&str] = &[
    "java.util.ArrayList",
    "java.util.LinkedList",
    "java.util.HashMap",
    "java.util.HashSet",
    "java.util.TreeMap",
    "java.util.TreeSet",
    "java.util.IdentityHashMap",
    "java.util.Hashtable",
];

/// Whether a stored value is a new mutable collection: a constructor of one of the classes above (an anonymous
/// subclass included) or `Arrays.asList`. Only the value itself counts, as SpotBugs sees the last call that makes
/// it: a wrapper such as `Collections.unmodifiableList(new ArrayList<>())`, a local variable or a call to one's own
/// method does not, and of a `?:` the last branch decides.
pub fn mutable_collection(context: &Context, value: Node) -> bool {
    let value = crate::java::types::expr::unwrap(value);
    match value.kind() {
        "object_creation_expression" => {
            let made = value.child_by_field_name("type").and_then(|written| context.resolver.type_node(written));
            let Some(crate::java::types::model::Type::Class(name, _)) = made else { return false };
            MUTABLE_COLLECTIONS.iter().any(|class| context.resolver.index.is_subtype(&name, class))
        }
        "method_invocation" => context
            .resolver
            .resolve_call(value)
            .is_some_and(|call| call.declaring == "java.util.Arrays" && call.method.name == "asList"),
        "ternary_expression" => value.child_by_field_name("alternative").is_some_and(|last| mutable_collection(context, last)),
        _ => false,
    }
}

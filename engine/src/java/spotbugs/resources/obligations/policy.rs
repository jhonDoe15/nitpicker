//! What one step does to the obligations FindUnsatisfiedObligation counts. SpotBugs counts open resources per type
//! and never tells two of a type apart, so a step opens or settles "a stream", not a given one. Measured on
//! SpotBugs 4.9.8:
//! - opened: `new` of a subtype of `FileInputStream`, `FileOutputStream`, `FileReader` or `FileWriter`;
//!   `createStatement` and `prepareStatement` (not `prepareCall`) on a `Connection` give a `Statement`, `executeQuery` on a
//!   `Statement` a `ResultSet`;
//! - opened too: `getResourceAsStream` on a `Class` gives an `InputStream`;
//! - settled: `close()` named on a subtype of the type (a `Statement`'s also settles a `ResultSet`); a static method or
//!   a constructor with a parameter of a subtype of the type, whatever the argument, or with a `Closeable` parameter
//!   given a value of the type (a subtype of the type whose constructor takes only one settles one more, except for
//!   the wrappers in `ONCE`, and a subclass of a wrapper in `DEEPER` one more again); an instance method with a `Closeable` parameter given one; a value of the type
//!   returned or stored into a field; the side of a `null` test where a value of the type is `null`; the end of a
//!   try-with-resources over one (see `closing`); a local of the type that an anonymous or local class created there
//!   uses; returning or storing a `ResultSet` also settles a `Statement`. What a step settles stays settled on its exception edges, what it opens does not;
//! - only checked exceptions make edges: what a call declares, a `throw` of a checked type. A `throw` of an unchecked
//!   one ends its path, caught or not.
use super::super::super::Context;
use super::helpers;
use crate::engine::source::{ancestor, named_children, walk};
use crate::java::flow::cfg::unwrap;
use crate::java::helpers::arguments;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use crate::java::types::scope::enclosing_types;
use tree_sitter::Node;

pub const TYPES: [&str; 6] = [
    "java.io.InputStream",
    "java.io.OutputStream",
    "java.io.Reader",
    "java.io.Writer",
    "java.sql.Statement",
    "java.sql.ResultSet",
];
pub const STATEMENT: usize = 4;
pub const RESULT_SET: usize = 5;
const MADE: [(&str, usize); 4] = [
    ("java.io.FileInputStream", 0),
    ("java.io.FileOutputStream", 1),
    ("java.io.FileReader", 2),
    ("java.io.FileWriter", 3),
];
const CLOSEABLE: &str = "java.io.Closeable";
const AUTO_CLOSEABLE: &str = "java.lang.AutoCloseable";
const BODIES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "lambda_expression",
    "static_initializer",
];
const STATEMENTS: &[&str] = &["createStatement", "prepareStatement"];
/// Wrappers whose constructor taking only a value of the type settles one obligation, not two.
const ONCE: [&str; 8] = [
    "java.io.BufferedInputStream",
    "java.io.DataInputStream",
    "java.io.ObjectInputStream",
    "java.io.BufferedOutputStream",
    "java.io.PrintStream",
    "java.io.DataOutputStream",
    "java.util.zip.GZIPOutputStream",
    "java.util.zip.DeflaterOutputStream",
];
/// Wrappers whose subclasses settle one obligation more.
const DEEPER: [&str; 2] = ["java.io.BufferedReader", "java.io.PrintWriter"];

/// How a step can leave its path by an exception.
pub enum Thrown {
    /// Checked exceptions, by class name.
    Checked(Vec<String>),
    /// A `throw` of an unchecked exception: the path ends with nothing to report.
    Unchecked,
}

#[derive(Default)]
pub struct Effect {
    pub settled: Vec<usize>,
    pub opened: Option<usize>,
    pub thrown: Option<Thrown>,
}

fn is_a(context: &Context, name: &str, of: &str) -> bool {
    name == of || context.resolver.index.is_subtype(name, of)
}

/// The obligation type a class stands for.
pub fn kind_of(context: &Context, name: &str) -> Option<usize> {
    TYPES.iter().position(|kind| is_a(context, name, kind))
}

fn kind_of_type(context: &Context, kind: Option<Type>) -> Option<usize> {
    match kind? {
        kind @ Type::Class(..) => kind_of(context, &kind.erased().name()),
        _ => None,
    }
}

/// The obligation type of a value as SpotBugs types it: a local declared as a wider type has the type of what is
/// stored into it, when every store agrees.
pub fn kind_of_value(context: &Context, value: Node) -> Option<usize> {
    kind_of_stored(context, value, &mut Vec::new())
}

fn kind_of_stored(context: &Context, value: Node, seen: &mut Vec<String>) -> Option<usize> {
    let value = unwrap(value);
    let written = context.resolver.type_of(value);
    let declared = kind_of_type(context, written.clone());
    if declared.is_some() || value.kind() != "identifier" {
        return declared;
    }
    let wider = match &written {
        Some(kind @ Type::Class(..)) => TYPES
            .iter()
            .any(|obligation| context.resolver.index.is_subtype(obligation, &kind.erased().name())),
        _ => false,
    };
    let name = context.text(value);
    let local = matches!(context.resolver.binding(value, name), Some(Binding::Local(_)));
    if !wider || !local || seen.iter().any(|known| known == name) {
        return None;
    }
    seen.push(name.to_string());
    let body = ancestor(value, BODIES)?;
    let mut assigned_values = Vec::new();
    walk(body, |node| {
        let (target, assigned) = match node.kind() {
            "variable_declarator" => (node.child_by_field_name("name"), node.child_by_field_name("value")),
            "assignment_expression" => (
                node.child_by_field_name("left").map(unwrap),
                node.child_by_field_name("right"),
            ),
            _ => return,
        };
        let same = target.is_some_and(|target| target.kind() == "identifier" && context.text(target) == name);
        assigned_values
            .extend(assigned.filter(|_| same && ancestor(node, BODIES).is_some_and(|around| around.id() == body.id())));
    });
    let stored: Vec<Option<usize>> = assigned_values
        .into_iter()
        .map(|assigned| kind_of_stored(context, assigned, seen))
        .collect();
    let first = *stored.first()?;
    stored.iter().all(|kind| *kind == first).then_some(first).flatten()
}

fn checked(context: &Context, name: &str) -> bool {
    !is_a(context, name, "java.lang.RuntimeException") && !is_a(context, name, "java.lang.Error")
}

fn declared(context: &Context, listed: Vec<Type>) -> Option<Thrown> {
    let names: Vec<String> = listed
        .iter()
        .map(|kind| kind.erased().name())
        .filter(|name| checked(context, name))
        .collect();
    (!names.is_empty()).then_some(Thrown::Checked(names))
}

/// What the parameters of a call settle: on a static method or a constructor every parameter of an obligation type,
/// on any method a `Closeable` parameter given a value of one, and outside `--spotbugs-exact` an `AutoCloseable` one
/// that a helper of the file closes (see `helpers`).
fn handed(context: &Context, call: Node, constructor: bool) -> Vec<usize> {
    let Some((resolved, _)) = context.resolver.call_formals(call) else {
        return Vec::new();
    };
    let owns = constructor || resolved.method.is_static;
    let given = arguments(call);
    let mut settled = Vec::new();
    for (position, parameter) in resolved.method.parameters.iter().enumerate() {
        let name = parameter.erased().name();
        let by_parameter = if owns && matches!(parameter, Type::Class(..)) {
            kind_of(context, &name)
        } else {
            None
        };
        let closes =
            || name == AUTO_CLOSEABLE && super::super::super::hardened() && helpers::closes(context, call, position);
        let by_argument = || {
            (name == CLOSEABLE || closes())
                .then(|| given.get(position).and_then(|value| kind_of_value(context, *value)))
                .flatten()
        };
        settled.extend(by_parameter.or_else(by_argument));
    }
    settled
}

fn owner(context: &Context, call: Node) -> Option<String> {
    let by = enclosing_types(context.resolver.scope, call).into_iter().next()?;
    super::super::super::calls::owner(context, call, &by)
}

fn invocation(context: &Context, call: Node) -> Effect {
    let name = call
        .child_by_field_name("name")
        .map(|name| context.text(name))
        .unwrap_or_default();
    let owner = owner(context, call);
    let on = |of: &str| owner.as_deref().is_some_and(|owner| is_a(context, owner, of));
    let mut effect = Effect {
        thrown: context
            .resolver
            .call_throws(call)
            .and_then(|listed| declared(context, listed)),
        ..Effect::default()
    };
    if (name == "close" || name == "getChannel") && arguments(call).is_empty() {
        effect
            .settled
            .extend(owner.as_deref().and_then(|owner| kind_of(context, owner)));
        if name == "close" && on(TYPES[STATEMENT]) {
            effect.settled.push(RESULT_SET);
        }
    } else {
        effect.settled = handed(context, call, false);
    }
    if name == "getResourceAsStream" && on("java.lang.Class") {
        effect.opened = Some(0);
    } else if STATEMENTS.contains(&name) && on("java.sql.Connection") {
        effect.opened = Some(STATEMENT);
    } else if name == "executeQuery" && on(TYPES[STATEMENT]) {
        effect.opened = Some(RESULT_SET);
    }
    effect
}

fn creation(context: &Context, step: Node) -> Effect {
    let made = step
        .child_by_field_name("type")
        .and_then(|written| context.resolver.type_node(written))
        .map(|kind| kind.erased().name());
    let thrown = context
        .resolver
        .resolve_constructor(step)
        .and_then(|called| declared(context, called.method.throws.clone()));
    let opened = made.as_deref().and_then(|made| {
        MADE.iter()
            .find(|(class, _)| is_a(context, made, class))
            .map(|(_, kind)| *kind)
    });
    let mut settled = handed(context, step, true);
    settled.extend(
        made.as_deref()
            .map(|made| wrapping(context, step, made))
            .unwrap_or_default(),
    );
    settled.extend(captured(context, step));
    Effect {
        settled,
        opened,
        thrown,
    }
}

/// Whether an assignment stores into a field.
fn into_field(context: &Context, step: Node) -> bool {
    let operator = step
        .child_by_field_name("operator")
        .map(|operator| context.text(operator));
    let Some(left) = step
        .child_by_field_name("left")
        .map(unwrap)
        .filter(|_| operator == Some("="))
    else {
        return false;
    };
    match left.kind() {
        "identifier" => matches!(
            context.resolver.binding(left, context.text(left)),
            Some(Binding::Field(..))
        ),
        "field_access" => true,
        _ => false,
    }
}

pub fn effect(context: &Context, step: Node) -> Effect {
    let settles = |value: Option<Node>| {
        let kind = value.and_then(|value| kind_of_value(context, value));
        let also = (kind == Some(RESULT_SET)).then_some(STATEMENT);
        Effect {
            settled: kind.into_iter().chain(also).collect(),
            ..Effect::default()
        }
    };
    match step.kind() {
        "method_invocation" => invocation(context, step),
        "object_creation_expression" => creation(context, step),
        "explicit_constructor_invocation" => {
            let thrown = context
                .resolver
                .call_throws(step)
                .and_then(|listed| declared(context, listed));
            Effect {
                settled: handed(context, step, true),
                thrown,
                ..Effect::default()
            }
        }
        "assignment_expression" if into_field(context, step) => settles(step.child_by_field_name("right")),
        "return_statement" => settles(
            named_children(step)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment")),
        ),
        "throw_statement" => {
            let thrown = named_children(step)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
                .and_then(|value| context.resolver.type_of(value))
                .map(|kind| kind.erased().name());
            let thrown = match thrown {
                Some(name) if !checked(context, &name) => Thrown::Unchecked,
                Some(name) => Thrown::Checked(vec![name]),
                None => Thrown::Checked(Vec::new()),
            };
            Effect {
                thrown: Some(thrown),
                ..Effect::default()
            }
        }
        _ => Effect::default(),
    }
}

/// The side of a test where a value of an obligation type is `null`: `true` when the test holds there.
pub fn null_side(context: &Context, test: Node) -> Option<(bool, usize)> {
    let test = unwrap(test);
    if test.kind() != "binary_expression" {
        return None;
    }
    let operator = test
        .child_by_field_name("operator")
        .map(|operator| context.text(operator))?;
    let (left, right) = (
        unwrap(test.child_by_field_name("left")?),
        unwrap(test.child_by_field_name("right")?),
    );
    let value = match (left.kind(), right.kind()) {
        ("null_literal", _) => right,
        (_, "null_literal") => left,
        _ => return None,
    };
    let kind = kind_of_value(context, value)?;
    match operator {
        "==" => Some((true, kind)),
        "!=" => Some((false, kind)),
        _ => None,
    }
}

/// The obligation types of the locals that the class a `new` makes captures: its own body, or the body of the local
/// class it names.
fn captured(context: &Context, step: Node) -> Vec<usize> {
    let own = named_children(step)
        .into_iter()
        .find(|part| part.kind() == "class_body");
    let local = || {
        let name = step.child_by_field_name("type").map(|written| context.text(written))?;
        let body = ancestor(step, BODIES)?;
        let mut found = None;
        walk(body, |node| {
            let named = node.kind() == "class_declaration"
                && node
                    .child_by_field_name("name")
                    .is_some_and(|own| context.text(own) == name);
            if named && found.is_none() {
                found = node.child_by_field_name("body");
            }
        });
        found
    };
    let Some(class) = own.or_else(local) else {
        return Vec::new();
    };
    let mut declared = Vec::new();
    walk(class, |node| {
        if matches!(
            node.kind(),
            "variable_declarator" | "formal_parameter" | "catch_formal_parameter" | "resource"
        ) {
            declared.extend(
                node.child_by_field_name("name")
                    .map(|name| context.text(name).to_string()),
            );
        }
    });
    let mut used: Vec<(String, usize)> = Vec::new();
    walk(class, |node| {
        let name = context.text(node);
        if node.kind() != "identifier"
            || declared.iter().any(|known| known == name)
            || used.iter().any(|(known, _)| known == name)
        {
            return;
        }
        if !matches!(context.resolver.binding(node, name), Some(Binding::Local(_))) {
            return;
        }
        if let Some(kind) = kind_of_value(context, node) {
            used.push((name.to_string(), kind));
        }
    });
    used.into_iter().map(|(_, kind)| kind).collect()
}

/// What a `new` of a type's own subtype taking only a value of that type settles beyond its parameter.
fn wrapping(context: &Context, step: Node, made: &str) -> Vec<usize> {
    let anonymous = named_children(step).into_iter().any(|part| part.kind() == "class_body");
    let Some((resolved, _)) = context
        .resolver
        .call_formals(step)
        .filter(|_| !anonymous && !ONCE.contains(&made))
    else {
        return Vec::new();
    };
    let [parameter] = resolved.method.parameters.as_slice() else {
        return Vec::new();
    };
    let Some(kind) = kind_of(context, &parameter.erased().name()).filter(|kind| kind_of(context, made) == Some(*kind))
    else {
        return Vec::new();
    };
    let deeper = DEEPER
        .iter()
        .any(|wrapper| made != *wrapper && context.resolver.index.is_subtype(made, wrapper));
    vec![kind; 1 + usize::from(deeper)]
}

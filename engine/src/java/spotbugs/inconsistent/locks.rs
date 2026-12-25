//! Whether an access is locked, as SpotBugs counts it (measured): the monitor held must be the one of the object
//! whose field is accessed. A `synchronized` method holds `this`; a `synchronized (x)` block holds `x`, where `x`
//! may be `this`, `Outer.this` or a local variable set once to either. A lock on another object, a
//! `java.util.concurrent` lock or a `static synchronized` method lock nothing here, and `other.f` is not locked by
//! holding `this`. A private instance method counts as locked when each of its calls from the class's own methods is
//! made on `this` with `this` locked; calls from constructors and initializers are left out, and a private method
//! only those call is not counted at all. A private method no one calls is not locked.
use super::super::Context;
use super::units::{Unit, Units, unit_of};
use crate::engine::source::{ancestor, walk};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::scope::{TYPE_DECLARATIONS, enclosing_types};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// How many steps a chain of locals, each set once from another, is followed.
const ALIAS_DEPTH: usize = 4;

/// What the private instance methods of a class are, by declaration id.
#[derive(Default)]
pub struct Privates {
    /// Called only from construction.
    construction: HashSet<usize>,
    locked: HashSet<usize>,
}

/// How a monitor or the object of an access is named: `this:Class` for an instance of a class around the code,
/// else the expression's text.
fn name<'a>(context: &Context<'a>, expression: Node<'a>) -> String {
    let mut expression = plain(expression);
    for _ in 0..ALIAS_DEPTH {
        let local = expression.kind() == "identifier"
            && matches!(
                context.resolver.binding(expression, context.text(expression)),
                Some(Binding::Local(_))
            );
        match local.then(|| assigned_once(context, expression)).flatten() {
            Some(value) => expression = plain(value),
            None => break,
        }
    }
    match expression.kind() {
        "this" => enclosing_types(context.resolver.scope, expression)
            .into_iter()
            .next()
            .map_or_else(|| "this".to_string(), |class| format!("this:{class}")),
        "field_access"
            if expression
                .child_by_field_name("field")
                .is_some_and(|field| field.kind() == "this") =>
        {
            let written = expression
                .child_by_field_name("object")
                .map(|object| context.text(object))
                .unwrap_or_default();
            let simple = written.rsplit('.').next().unwrap_or(written);
            let found = enclosing_types(context.resolver.scope, expression)
                .into_iter()
                .find(|class| class.rsplit(['.', '$']).next() == Some(simple));
            found.map_or_else(|| written.to_string(), |class| format!("this:{class}"))
        }
        _ => context.text(expression).replace(char::is_whitespace, ""),
    }
}

fn plain(mut node: Node) -> Node {
    loop {
        node = unwrap(node);
        match node.kind() {
            "cast_expression" => match node.child_by_field_name("value") {
                Some(value) => node = value,
                None => return node,
            },
            _ => return node,
        }
    }
}

/// What a local variable is set to, when it is declared with a value and never assigned again.
fn assigned_once<'a>(context: &Context<'a>, local: Node<'a>) -> Option<Node<'a>> {
    let wanted = context.text(local);
    let scope = ancestor(
        local,
        &[
            "lambda_expression",
            "method_declaration",
            "constructor_declaration",
            "static_initializer",
        ],
    )?;
    let mut value = None;
    let mut declared = 0;
    let mut changed = false;
    walk(scope, |node| match node.kind() {
        "variable_declarator"
            if node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == wanted) =>
        {
            declared += 1;
            value = node.child_by_field_name("value");
        }
        "enhanced_for_statement" | "catch_formal_parameter" | "formal_parameter" | "resource" => {
            changed |= node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == wanted);
        }
        "assignment_expression" => {
            changed |= node
                .child_by_field_name("left")
                .is_some_and(|left| left.kind() == "identifier" && context.text(left) == wanted)
        }
        "update_expression" => {
            changed |= node
                .named_child(0)
                .is_some_and(|operand| operand.kind() == "identifier" && context.text(operand) == wanted)
        }
        _ => {}
    });
    if declared == 1 && !changed { value } else { None }
}

/// The object whose field an access reads or writes: the instance around for a bare name.
fn object<'a>(context: &Context<'a>, access: Node<'a>) -> Option<String> {
    match access.kind() {
        "field_access" => access.child_by_field_name("object").map(|object| name(context, object)),
        _ => {
            let (declaring, _) = super::super::fields::field_key(context, access)?;
            let index = context.resolver.index;
            let around = enclosing_types(context.resolver.scope, access);
            around
                .into_iter()
                .find(|class| index.is_subtype(class, &declaring))
                .map(|class| format!("this:{class}"))
        }
    }
}

/// The monitors held at a node of a unit: its `synchronized` blocks and, for a `synchronized` instance method, `this`.
fn held<'a>(context: &Context<'a>, units: &Units, unit: &Unit<'a>, monitors: &[Node<'a>]) -> HashSet<String> {
    let mut found: HashSet<String> = monitors
        .iter()
        .filter_map(|block| block.named_child(0))
        .map(|lock| name(context, lock))
        .collect();
    if let Unit::Method(method) = unit {
        if has_modifier(*method, "synchronized") && !has_modifier(*method, "static") {
            found.extend(units.class_of(*method).map(|class| format!("this:{class}")));
        }
    }
    found
}

/// Where the monitor of an access's object is held.
#[derive(Clone, Copy, PartialEq)]
pub enum Held {
    No,
    /// In the code that makes the access.
    Here,
    /// By every caller of the private method that makes the access.
    Callers,
}

/// Whether an access in a unit is made with the monitor of its object held.
pub fn locked<'a>(
    context: &Context<'a>,
    units: &mut Units<'_, 'a>,
    unit: &Unit<'a>,
    monitors: &[Node<'a>],
    access: Node<'a>,
) -> Held {
    let Some(object) = object(context, access) else {
        return Held::No;
    };
    if held(context, units, unit, monitors).contains(&object) {
        return Held::Here;
    }
    let Unit::Method(method) = unit else { return Held::No };
    let Some(class) = units.class_of(*method) else {
        return Held::No;
    };
    let callers = object == format!("this:{class}") && privates(units, &class).locked.contains(&method.id());
    if callers { Held::Callers } else { Held::No }
}

/// Whether a private method is called only from constructors and initializers (directly or through such methods).
pub fn construction_only(units: &mut Units, class: &str, method: Node) -> bool {
    privates(units, class).construction.contains(&method.id())
}

fn privates<'u>(units: &'u mut Units, class: &str) -> &'u Privates {
    if !units.privates.contains_key(class) {
        let found = units
            .context
            .classes
            .get(class)
            .map(|declaration| of_class(units, class, *declaration))
            .unwrap_or_default();
        units.privates.insert(class.to_string(), found);
    }
    &units.privates[class]
}

/// One call of a private method: the callee, the method it is made in (`None` for construction), whether it is made
/// on `this`, and whether `this` is locked there.
struct Call {
    callee: usize,
    from: Option<usize>,
    on_this: bool,
    locked: bool,
}

fn of_class<'a>(units: &Units<'_, 'a>, class: &str, declaration: Node<'a>) -> Privates {
    let context = units.context;
    let mut private: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    walk(declaration, |node| {
        let own = node.kind() == "method_declaration"
            && ancestor(node, TYPE_DECLARATIONS).is_some_and(|holder| holder.id() == declaration.id());
        if own && has_modifier(node, "private") && !has_modifier(node, "static") {
            let name = node
                .child_by_field_name("name")
                .map(|name| context.text(name).to_string())
                .unwrap_or_default();
            let arity = node.child_by_field_name("parameters").map_or(0, |list| {
                crate::engine::source::named_children(list)
                    .iter()
                    .filter(|part| part.kind().ends_with("parameter"))
                    .count()
            });
            private.entry(name).or_default().push((arity, node.id()));
        }
    });
    let mut calls = Vec::new();
    walk(context.file.tree.root_node(), |node| {
        if node.kind() != "method_invocation" {
            return;
        }
        let Some(name) = node.child_by_field_name("name").map(|name| context.text(name)) else {
            return;
        };
        let Some(fits) = private.get(name) else { return };
        let Some(call) = context
            .resolver
            .resolve_call(node)
            .filter(|call| call.declaring == class && call.method.is_private)
        else {
            return;
        };
        let Some(callee) = fits
            .iter()
            .find(|(arity, _)| *arity == call.method.parameters.len())
            .map(|(_, id)| *id)
        else {
            return;
        };
        calls.push(call_of(context, units, class, node, callee));
    });
    settle(&calls)
}

fn call_of<'a>(context: &Context<'a>, units: &Units<'_, 'a>, class: &str, call: Node<'a>, callee: usize) -> Call {
    let (unit, monitors) = unit_of(call);
    let this = format!("this:{class}");
    let on_this = call
        .child_by_field_name("object")
        .is_none_or(|object| name(context, object) == this);
    let in_class = |method: Node| units.class_of(method).as_deref() == Some(class);
    let locked = on_this && held(context, units, &unit, &monitors).contains(&this);
    let around = |node: Node| {
        enclosing_types(context.resolver.scope, node)
            .first()
            .map(String::as_str)
            == Some(class)
    };
    let from = match unit {
        Unit::Construction if around(call) => None,
        Unit::Method(method) if in_class(method) => Some(method.id()),
        Unit::Lambda(lambda) if around(lambda) => Some(lambda.id()),
        _ => {
            return Call {
                callee,
                from: Some(usize::MAX),
                on_this: false,
                locked: false,
            };
        }
    };
    Call {
        callee,
        from,
        on_this,
        locked,
    }
}

/// Which private methods only construction calls, and which are locked, from their calls.
fn settle(calls: &[Call]) -> Privates {
    let called: HashSet<usize> = calls.iter().map(|call| call.callee).collect();
    let mut construction = called.clone();
    loop {
        let open: Vec<usize> = calls
            .iter()
            .filter(|call| {
                call.from.is_some_and(|from| !construction.contains(&from)) && construction.contains(&call.callee)
            })
            .map(|call| call.callee)
            .collect();
        if open.is_empty() {
            break;
        }
        construction.retain(|id| !open.contains(id));
    }
    let counted = |call: &&Call| call.from.is_some_and(|from| !construction.contains(&from));
    let mut locked: HashSet<usize> = called
        .iter()
        .copied()
        .filter(|id| !construction.contains(id) && calls.iter().filter(counted).any(|call| call.callee == *id))
        .collect();
    loop {
        let open: Vec<usize> = calls
            .iter()
            .filter(counted)
            .filter(|call| {
                locked.contains(&call.callee)
                    && !(call.on_this && (call.locked || call.from.is_some_and(|from| locked.contains(&from))))
            })
            .map(|call| call.callee)
            .collect();
        if open.is_empty() {
            return Privates { construction, locked };
        }
        locked.retain(|id| !open.contains(id));
    }
}

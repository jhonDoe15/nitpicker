//! FindUselessObjects rebuilt from what SpotBugs reports on test code (lab runs; behaviour learned from reports,
//! not from its source):
//! - UC_USELESS_OBJECT: a local variable set once to a new collection, map, `StringBuilder` or array that the
//!   method only ever changes: each use is a call on it whose result is thrown away, or (arrays) a store into an
//!   element. The finding sits on the line of the `new`. A variable that is read, returned, passed on, aliased,
//!   used by a lambda or a `synchronized` block, or never used at all is not reported, and nor are the
//!   thread-safe and atomic classes, `StringBuffer` and arrays of `Object`.
//! - UC_USELESS_OBJECT_STACK: the same objects made and changed in one statement, `new ArrayList<String>().add(x);`.
//! - UC_USELESS_VOID_METHOD: a `void` method that holds nothing but such objects and the calls changing them
//!   (arguments without calls), with the conditions and counting loops around them, on the line of the closing
//!   brace. Only the plain collections and `StringBuilder`, for
//!   which SpotBugs gives medium priority; for arrays, `LinkedList` and methods with nothing but unused values it
//!   gives other priorities that are not learned yet, so the engine does not report those methods.
use super::super::{Context, names, place};
use super::nested;
use crate::engine::source::{ancestor, children, named_children, parent, walk};
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const OBJECT: &str = "UC_USELESS_OBJECT";
pub const STACK: &str = "UC_USELESS_OBJECT_STACK";
pub const VOID: &str = "UC_USELESS_VOID_METHOD";

/// Classes SpotBugs follows as useless objects.
const TRACKED: &[&str] = &[
    "java.util.ArrayList",
    "java.util.LinkedList",
    "java.util.HashMap",
    "java.util.TreeMap",
    "java.util.HashSet",
    "java.util.TreeSet",
    "java.util.Vector",
    "java.util.ArrayDeque",
    "java.lang.StringBuilder",
];

/// The calls that change what they are called on; SpotBugs asks for one before it calls an object useless.
const MUTATORS: &[&str] = &[
    "add", "addAll", "addFirst", "addLast", "put", "putAll", "putIfAbsent", "append", "insert", "push", "offer", "offerFirst", "offerLast", "set",
];

fn mutates(context: &Context, call: Node) -> bool {
    call.child_by_field_name("name").is_some_and(|name| MUTATORS.contains(&context.text(name)))
}

/// The ones whose useless methods SpotBugs gives medium priority.
const MEDIUM: &[&str] = &[
    "java.util.ArrayList",
    "java.util.HashMap",
    "java.util.TreeMap",
    "java.util.HashSet",
    "java.util.Vector",
    "java.util.ArrayDeque",
    "java.lang.StringBuilder",
];

struct Useless<'a> {
    name: String,
    value: Node<'a>,
    uses: Vec<Node<'a>>,
    medium: bool,
    array: bool,
}

pub fn member<'a>(context: &Context<'a>, member: Node<'a>) {
    if !matches!(member.kind(), "method_declaration" | "constructor_declaration") {
        return;
    }
    let Some(body) = member.child_by_field_name("body") else { return };
    let Some(label) = names::around(context, body) else { return };
    let mut declarations = Vec::new();
    let mut stack = Vec::new();
    let mut declared: Vec<String> = Vec::new();
    collect(context, member, body, &mut declarations, &mut stack, &mut declared);
    let mut useless = Vec::new();
    for (name, value) in declarations {
        if declared.iter().filter(|other| **other == name).count() != 1 {
            continue;
        }
        if let Some(found) = judge(context, body, name, value) {
            useless.push(found);
        }
    }
    for found in &useless {
        context.report_listed(
            OBJECT,
            found.value,
            context.line(found.value),
            format!("Useless object stored in variable {} of method {label}", found.name),
            place::function(&label),
            2,
            vec![found.name.clone(), label.clone()],
        );
    }
    for call in stack {
        context.report_listed(
            STACK,
            call,
            context.line(call),
            format!("Useless object created in method {label}"),
            place::function(&label),
            2,
            vec![label.clone()],
        );
    }
    if let Some(first) = only_useless(context, member, body, &useless) {
        context.report_listed(
            VOID,
            first,
            context.line_at(body.end_byte() - 1),
            format!("Method {label} seems to be useless"),
            place::function(&label),
            2,
            vec![label.clone()],
        );
    }
}

/// The names of everything the method declares, its local variable declarations that set a new object, and its
/// statements that make and change an object at once.
fn collect<'a>(
    context: &Context<'a>,
    member: Node<'a>,
    node: Node<'a>,
    declarations: &mut Vec<(String, Node<'a>)>,
    stack: &mut Vec<Node<'a>>,
    declared: &mut Vec<String>,
) {
    if node.id() != member.id() && (nested(node) || node.kind() == "lambda_expression") {
        return;
    }
    match node.kind() {
        "formal_parameter" | "spread_parameter" | "catch_formal_parameter" => {
            declared.extend(super::assign::parameter_name(node).map(|name| context.text(name).to_string()));
        }
        "variable_declarator" => {
            let name = node.child_by_field_name("name");
            declared.extend(name.map(|name| context.text(name).to_string()));
            let local = parent(node).filter(|holder| holder.kind() == "local_variable_declaration");
            let direct = local.and_then(parent).is_some_and(|holder| holder.kind() == "block");
            if let (Some(name), Some(value), true) = (name, node.child_by_field_name("value"), direct) {
                if tracked_value(context, local.unwrap_or(node), value) {
                    declarations.push((context.text(name).to_string(), value));
                }
            }
        }
        "enhanced_for_statement" => {
            declared.extend(node.child_by_field_name("name").map(|name| context.text(name).to_string()));
        }
        "expression_statement" => {
            let call = named_children(node).into_iter().find(|part| !part.kind().ends_with("comment"));
            if let Some(call) = call.filter(|call| call.kind() == "method_invocation") {
                let creation = call.child_by_field_name("object").filter(|object| object.kind() == "object_creation_expression");
                if creation.is_some_and(|creation| made_of_tracked(context, creation) && calm(call) && mutates(context, call)) {
                    stack.push(node);
                }
            }
        }
        _ => {}
    }
    for part in children(node) {
        collect(context, member, part, declarations, stack, declared);
    }
}

/// `new T(...)` of a followed class without a body, or an array of anything but `Object`.
fn tracked_value(context: &Context, declaration: Node, value: Node) -> bool {
    match value.kind() {
        "object_creation_expression" => made_of_tracked(context, value),
        "array_creation_expression" => {
            let element = value.child_by_field_name("type").map(|written| context.text(written));
            element.is_some_and(|element| element != "Object" && element != "java.lang.Object")
        }
        "array_initializer" => {
            let written = declaration.child_by_field_name("type").map(|written| context.text(written).replace(' ', ""));
            written.is_some_and(|written| written.ends_with("[]") && !written.starts_with("Object["))
        }
        _ => false,
    }
}

fn made_of_tracked(context: &Context, creation: Node) -> bool {
    if creation.child_by_field_name("object").is_some() || children(creation).iter().any(|part| part.kind() == "class_body") {
        return false;
    }
    match context.resolver.type_of(creation) {
        Some(Type::Class(name, _)) => TRACKED.contains(&name.as_str()),
        _ => false,
    }
}

/// Whether the call has nothing in its arguments that runs code of its own.
fn calm(call: Node) -> bool {
    let mut calm = true;
    if let Some(arguments) = call.child_by_field_name("arguments") {
        walk(arguments, |part| {
            calm &= !matches!(part.kind(), "lambda_expression" | "method_reference" | "class_body");
        });
    }
    calm
}

/// Decides whether a variable set to a new object is only changed.
fn judge<'a>(context: &Context<'a>, body: Node<'a>, name: String, value: Node<'a>) -> Option<Useless<'a>> {
    let array = value.kind() != "object_creation_expression";
    let mut uses = Vec::new();
    let mut ok = true;
    walk(body, |part| {
        if part.kind() != "identifier" || context.text(part) != name || part.start_byte() <= value.start_byte() {
            return;
        }
        if !matches!(context.resolver.binding(part, &name), Some(Binding::Local(_))) {
            return;
        }
        if ancestor(part, &["lambda_expression", "class_body"]).is_some_and(|inner| inner.start_byte() > body.start_byte()) {
            ok = false;
            return;
        }
        match changing(part, array) {
            Some(statement) if array || calm(statement) => uses.push(statement),
            _ => ok = false,
        }
    });
    if !ok || uses.is_empty() || (!array && !uses.iter().any(|call| mutates(context, *call))) {
        return None;
    }
    let medium = !array
        && matches!(context.resolver.type_of(value), Some(Type::Class(class, _)) if MEDIUM.contains(&class.as_str()));
    Some(Useless { name, value, uses, medium, array })
}

/// The statement a use of the variable is: a call on it whose result is dropped, or a store into an element.
fn changing(part: Node, array: bool) -> Option<Node> {
    let holder = parent(part)?;
    if !array && holder.kind() == "method_invocation" {
        let on = holder.child_by_field_name("object").is_some_and(|object| object.id() == part.id());
        return (on && parent(holder)?.kind() == "expression_statement").then_some(holder);
    }
    if array && holder.kind() == "array_access" {
        let mut top = holder;
        while let Some(outer) = parent(top).filter(|outer| outer.kind() == "array_access") {
            if outer.child_by_field_name("array").is_none_or(|inner| inner.id() != top.id()) {
                return None;
            }
            top = outer;
        }
        let store = parent(top).filter(|store| store.kind() == "assignment_expression")?;
        let plain = store.child_by_field_name("operator").is_some_and(|operator| operator.kind() == "=");
        let left = store.child_by_field_name("left").is_some_and(|left| left.id() == top.id());
        return (plain && left && parent(store)?.kind() == "expression_statement").then_some(store);
    }
    None
}

/// The first value of a `void` method whose body is only followed objects and calls changing them, with the
/// conditions and counting loops around them.
fn only_useless<'a>(context: &Context<'a>, member: Node<'a>, body: Node<'a>, useless: &[Useless<'a>]) -> Option<Node<'a>> {
    let void = member.child_by_field_name("type").is_some_and(|written| written.kind() == "void_type");
    if member.kind() != "method_declaration" || !void || crate::java::helpers::has_modifier(member, "synchronized") {
        return None;
    }
    if useless.is_empty() || useless.iter().any(|found| found.array || !found.medium) {
        return None;
    }
    let statements: Vec<Node> = named_children(body).into_iter().filter(|part| !part.kind().ends_with("comment")).collect();
    let first = statements.first().filter(|first| first.kind() == "local_variable_declaration")?;
    if !statements.iter().all(|statement| plain(context, *statement, useless)) {
        return None;
    }
    children(*first).into_iter().find(|part| part.kind() == "variable_declarator")?.child_by_field_name("value")
}

/// Whether an expression runs no code of its own: no calls, `new`, stores or lambdas.
fn simple(node: Node) -> bool {
    let mut simple = true;
    walk(node, |part| {
        simple &= !matches!(
            part.kind(),
            "method_invocation"
                | "object_creation_expression"
                | "array_creation_expression"
                | "assignment_expression"
                | "update_expression"
                | "lambda_expression"
                | "method_reference"
        );
    });
    simple
}

/// Whether a statement only makes followed objects, changes them, or decides whether to (`if`, a loop counting an
/// `int` up or down) around such statements.
fn plain<'a>(context: &Context<'a>, statement: Node<'a>, useless: &[Useless<'a>]) -> bool {
    let inner = |part: Option<Node<'a>>| part.is_none_or(|part| plain(context, part, useless));
    match statement.kind() {
        "local_variable_declaration" => children(statement).into_iter().filter(|part| part.kind() == "variable_declarator").all(|declarator| {
            let name = declarator.child_by_field_name("name").map(|name| context.text(name));
            useless.iter().any(|found| Some(found.name.as_str()) == name && declarator.child_by_field_name("value").is_some_and(|value| value.id() == found.value.id()))
        }),
        "expression_statement" => {
            let call = named_children(statement).into_iter().find(|part| !part.kind().ends_with("comment"));
            call.is_some_and(|call| {
                let mine = useless.iter().any(|found| found.uses.iter().any(|used| used.id() == call.id()));
                mine && mutates(context, call) && call.child_by_field_name("arguments").is_none_or(simple)
            })
        }
        "return_statement" => named_children(statement).iter().all(|part| part.kind().ends_with("comment")),
        "block" => named_children(statement).into_iter().filter(|part| !part.kind().ends_with("comment")).all(|part| plain(context, part, useless)),
        "if_statement" => {
            let condition = statement.child_by_field_name("condition");
            condition.is_some_and(simple) && inner(statement.child_by_field_name("consequence")) && inner(statement.child_by_field_name("alternative"))
        }
        "for_statement" => {
            let counter = |part: Option<Node>| part.is_none_or(simple);
            let init = statement.child_by_field_name("init");
            let ints = init.is_none_or(|init| init.kind() == "local_variable_declaration" && children(init).iter().any(|part| part.kind() == "integral_type") && simple(init));
            let update = statement.child_by_field_name("update");
            let counts = update.is_none_or(|update| update.kind() == "update_expression" && children(update).iter().any(|part| part.kind() == "identifier"));
            ints && counts && counter(statement.child_by_field_name("condition")) && inner(statement.child_by_field_name("body"))
        }
        _ => false,
    }
}

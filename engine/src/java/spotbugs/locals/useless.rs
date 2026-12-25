//! FindUselessObjects rebuilt from what SpotBugs reports on test code (lab runs; behaviour learned from reports,
//! not from its source):
//! - UC_USELESS_OBJECT: a local variable set once to a new collection, map, `StringBuilder` or array that the
//!   method only ever changes: each use is a call on it whose result is thrown away, or (arrays) a store into an
//!   element, up to a statement of the same block that stores a fresh value into it (`replaced`). A local declared
//!   without a value counts from its first store (`first_store`). The finding sits on the line of the `new`. A variable that is read, returned, passed on, aliased,
//!   used by a lambda or a `synchronized` block, or never used at all is not reported, and nor are the
//!   thread-safe and atomic classes, `StringBuffer` and arrays of `Object`. An object of a class of the run counts
//!   too when its constructor has no side effect and each use is a call whose result is thrown away to a method
//!   that changes nothing but the object, a store into one of its fields, or a change to what a field holds; at
//!   least one use has to change it. Whether the methods do is known only for the whole run, so those findings
//!   wait (`returns::Wait::Useless`). The body of a lambda is a method of its own here, as it is to SpotBugs:
//!   an object made there and only changed is reported (UC_USELESS_OBJECT only).
//! - UC_USELESS_OBJECT_STACK: the same objects made and changed in one statement, `new ArrayList<String>().add(x);`.
//! - UC_USELESS_VOID_METHOD: a `void` method that holds nothing but such objects and the calls changing them
//!   (arguments without calls), with the conditions and counting loops around them, on the line of the closing
//!   brace. Only the plain collections and `StringBuilder`, for
//!   which SpotBugs gives medium priority; for arrays, `LinkedList` and methods with nothing but unused values it
//!   gives other priorities that are not learned yet, so the engine does not report those methods.
use super::super::{Context, lombok, names, place, returns};
use super::nested;
use crate::engine::finding::Finding;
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
    "add",
    "addAll",
    "addFirst",
    "addLast",
    "put",
    "putAll",
    "putIfAbsent",
    "append",
    "insert",
    "push",
    "offer",
    "offerFirst",
    "offerLast",
    "set",
];

fn mutates(context: &Context, call: Node) -> bool {
    call.child_by_field_name("name")
        .is_some_and(|name| MUTATORS.contains(&context.text(name)))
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
    let Some(body) = member.child_by_field_name("body") else {
        return;
    };
    let Some(label) = names::around(context, body) else {
        return;
    };
    let useless = unit(context, member, body, &label);
    let mut stack = Vec::new();
    collect(context, member, body, &mut Vec::new(), &mut stack, &mut Vec::new());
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
    let locked = empty_locked(context, member, body).then_some(body);
    if let Some(first) = only_useless(context, member, body, &useless).or(locked) {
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
    for lambda in lambdas(member, body) {
        let Some(inner) = lambda
            .child_by_field_name("body")
            .filter(|inner| inner.kind() == "block")
        else {
            continue;
        };
        let Some(label) = names::around(context, inner) else {
            continue;
        };
        unit(context, lambda, inner, &label);
    }
}

/// The lambdas with a block body in a body, not those of a class declared inside it.
fn lambdas<'a>(root: Node<'a>, node: Node<'a>) -> Vec<Node<'a>> {
    if node.id() != root.id() && nested(node) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for part in children(node) {
        if part.kind() == "lambda_expression" {
            found.push(part);
        }
        found.extend(lambdas(root, part));
    }
    found
}

/// Reports the useless objects of a method or lambda body and returns those of followed classes.
fn unit<'a>(context: &Context<'a>, root: Node<'a>, body: Node<'a>, label: &str) -> Vec<Useless<'a>> {
    let mut declarations = Vec::new();
    let mut declared: Vec<String> = Vec::new();
    collect(context, root, body, &mut declarations, &mut Vec::new(), &mut declared);
    let mut useless = Vec::new();
    for (name, value) in declarations {
        if declared.iter().filter(|other| **other == name).count() != 1 {
            continue;
        }
        if made_of_run(context, value) {
            if let Some((wait, finding)) = own(context, body, &name, value, label) {
                context.useless.borrow_mut().push((wait, finding));
            }
        } else if let Some(found) = judge(context, body, name, value) {
            useless.push(found);
        }
    }
    for found in &useless {
        context.report_listed(
            OBJECT,
            found.value,
            context.line(found.value),
            format!("Useless object stored in variable {} of method {label}", found.name),
            place::function(label),
            2,
            vec![found.name.clone(), label.to_string()],
        );
    }
    useless
}

/// `new T(...)` of a class of the run, without a body of its own.
fn made_of_run(context: &Context, value: Node) -> bool {
    if value.kind() != "object_creation_expression"
        || value.child_by_field_name("object").is_some()
        || children(value).iter().any(|part| part.kind() == "class_body")
    {
        return false;
    }
    matches!(context.resolver.type_of(value), Some(Type::Class(name, _)) if context.resolver.index.from_source(&name))
}

/// Where a statement of the block that declares the variable stores a new value into it without reading it
/// (`v = new T();`, `v = make();`): uses from there on belong to that value, so SpotBugs calls the first object
/// useless when it was only changed before. A store in a branch or loop of its own does not count.
fn replaced(context: &Context, name: &str, value: Node) -> usize {
    let block = parent(value).and_then(parent).and_then(parent);
    let statements = block.map(named_children).unwrap_or_default();
    let store = statements
        .into_iter()
        .filter(|statement| statement.start_byte() > value.start_byte() && statement.kind() == "expression_statement")
        .find_map(|statement| {
            let assignment = named_children(statement)
                .into_iter()
                .find(|part| part.kind() == "assignment_expression")?;
            let left = assignment.child_by_field_name("left")?;
            let right = assignment.child_by_field_name("right")?;
            let mut reads = false;
            walk(right, |part| {
                reads |= part.kind() == "identifier" && context.text(part) == name
            });
            let plain = assignment
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "=");
            (left.kind() == "identifier" && context.text(left) == name && plain && !reads)
                .then(|| statement.start_byte())
        });
    store.unwrap_or(usize::MAX)
}

/// The finding on a variable set to a new object of a class of the run, with what it waits for: each use is a call
/// on it whose result is dropped, a store into a field of it, or a change to what a field holds.
fn own<'a>(
    context: &Context<'a>,
    body: Node<'a>,
    name: &str,
    value: Node<'a>,
    label: &str,
) -> Option<(returns::Wait, Finding)> {
    let made = returns::key_of(&context.resolver.resolve_constructor(value)?);
    let mut calls = Vec::new();
    let mut changed = false;
    let mut ok = true;
    let until = replaced(context, name, value);
    walk(body, |part| {
        let outside = part.start_byte() <= value.start_byte() || part.start_byte() >= until;
        if !ok || part.kind() != "identifier" || context.text(part) != name || outside {
            return;
        }
        if !matches!(context.resolver.binding(part, name), Some(Binding::Local(_))) {
            return;
        }
        if ancestor(part, &["lambda_expression", "class_body"])
            .is_some_and(|inner| inner.start_byte() > body.start_byte())
        {
            ok = false;
            return;
        }
        match own_use(context, part) {
            Some(Some(call)) => calls.push(call),
            Some(None) => changed = true,
            None => ok = false,
        }
    });
    if !ok || (calls.is_empty() && !changed) {
        return None;
    }
    let message = format!("Useless object stored in variable {name} of method {label}");
    let finding = context.finding_listed(
        OBJECT,
        value,
        context.line(value),
        message,
        place::function(label),
        vec![name.to_string(), label.to_string()],
    )?;
    Some((
        returns::Wait::Useless { made, calls, changed },
        Finding {
            priority: Some(2),
            ..finding
        },
    ))
}

/// A use of a variable holding an object of the run: `Some(Some(key))` for a call on it whose result is dropped,
/// `Some(None)` for a store into one of its fields or a change to what a field holds, `None` for anything else.
fn own_use(context: &Context, part: Node) -> Option<Option<returns::Key>> {
    let holder = parent(part)?;
    let statement = |node: Node| parent(node).is_some_and(|outer| outer.kind() == "expression_statement");
    let on = |call: Node, object: Node| {
        call.child_by_field_name("object")
            .is_some_and(|inner| inner.id() == object.id())
    };
    match holder.kind() {
        "method_invocation" if on(holder, part) && statement(holder) && calm(holder) => {
            let call = context.resolver.resolve_call(holder)?;
            context
                .resolver
                .index
                .from_source(&call.declaring)
                .then(|| Some(returns::key_of(&call)))
        }
        "field_access" if on(holder, part) => {
            let outer = parent(holder)?;
            let changes = match outer.kind() {
                "assignment_expression" => outer
                    .child_by_field_name("left")
                    .is_some_and(|left| left.id() == holder.id()),
                "update_expression" => true,
                "method_invocation" => on(outer, holder) && calm(outer) && mutates(context, outer),
                _ => false,
            };
            (changes && statement(outer)).then_some(None)
        }
        _ => None,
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
                if tracked_value(context, local.unwrap_or(node), value) || made_of_run(context, value) {
                    declarations.push((context.text(name).to_string(), value));
                }
            }
        }
        "assignment_expression" => {
            if let Some((name, value)) = first_store(context, member, node) {
                if tracked_value(context, node, value) || made_of_run(context, value) {
                    declarations.push((name, value));
                }
            }
        }
        "enhanced_for_statement" => {
            declared.extend(
                node.child_by_field_name("name")
                    .map(|name| context.text(name).to_string()),
            );
        }
        "expression_statement" => {
            let call = named_children(node)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"));
            if let Some(call) = call.filter(|call| call.kind() == "method_invocation") {
                let creation = call
                    .child_by_field_name("object")
                    .filter(|object| object.kind() == "object_creation_expression");
                if creation
                    .is_some_and(|creation| made_of_tracked(context, creation) && calm(call) && mutates(context, call))
                {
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

/// The name and value of `v = value;` when it is the first store into a local declared without a value
/// (`T v; v = new T();`): SpotBugs follows that object as it does one set by the declaration.
fn first_store<'a>(context: &Context<'a>, root: Node<'a>, assignment: Node<'a>) -> Option<(String, Node<'a>)> {
    let left = assignment
        .child_by_field_name("left")
        .filter(|left| left.kind() == "identifier")?;
    let value = assignment.child_by_field_name("right")?;
    let plain = assignment
        .child_by_field_name("operator")
        .is_some_and(|operator| context.text(operator) == "=");
    if !plain || parent(assignment)?.kind() != "expression_statement" {
        return None;
    }
    let name = context.text(left);
    let (mut bare, mut earlier) = (false, false);
    walk(root, |part| match part.kind() {
        "variable_declarator"
            if part
                .child_by_field_name("name")
                .is_some_and(|named| context.text(named) == name) =>
        {
            bare = part.child_by_field_name("value").is_none()
                && parent(part).is_some_and(|holder| holder.kind() == "local_variable_declaration");
        }
        "assignment_expression" if part.start_byte() < assignment.start_byte() => {
            earlier |= part
                .child_by_field_name("left")
                .is_some_and(|other| other.kind() == "identifier" && context.text(other) == name);
        }
        _ => {}
    });
    (bare && !earlier).then(|| (name.to_string(), value))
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
            let written = declaration
                .child_by_field_name("type")
                .map(|written| context.text(written).replace(' ', ""));
            written.is_some_and(|written| written.ends_with("[]") && !written.starts_with("Object["))
        }
        _ => false,
    }
}

fn made_of_tracked(context: &Context, creation: Node) -> bool {
    if creation.child_by_field_name("object").is_some()
        || children(creation).iter().any(|part| part.kind() == "class_body")
    {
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
    let until = replaced(context, &name, value);
    walk(body, |part| {
        if part.kind() != "identifier"
            || context.text(part) != name
            || part.start_byte() <= value.start_byte()
            || part.start_byte() >= until
        {
            return;
        }
        if !matches!(context.resolver.binding(part, &name), Some(Binding::Local(_))) {
            return;
        }
        if ancestor(part, &["lambda_expression", "class_body"])
            .is_some_and(|inner| inner.start_byte() > body.start_byte())
        {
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
    Some(Useless {
        name,
        value,
        uses,
        medium,
        array,
    })
}

/// The statement a use of the variable is: a call on it whose result is dropped, or a store into an element.
fn changing(part: Node, array: bool) -> Option<Node> {
    let holder = parent(part)?;
    if !array && holder.kind() == "method_invocation" {
        let on = holder
            .child_by_field_name("object")
            .is_some_and(|object| object.id() == part.id());
        return (on && parent(holder)?.kind() == "expression_statement").then_some(holder);
    }
    if array && holder.kind() == "array_access" {
        let mut top = holder;
        while let Some(outer) = parent(top).filter(|outer| outer.kind() == "array_access") {
            if outer
                .child_by_field_name("array")
                .is_none_or(|inner| inner.id() != top.id())
            {
                return None;
            }
            top = outer;
        }
        let store = parent(top).filter(|store| store.kind() == "assignment_expression")?;
        let plain = store
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=");
        let left = store
            .child_by_field_name("left")
            .is_some_and(|left| left.id() == top.id());
        return (plain && left && parent(store)?.kind() == "expression_statement").then_some(store);
    }
    None
}

/// An empty `void` method under Lombok's `@Synchronized`, whose compiled form holds only the lock (#4605).
fn empty_locked(context: &Context, member: Node, body: Node) -> bool {
    let void = member
        .child_by_field_name("type")
        .is_some_and(|written| written.kind() == "void_type");
    let empty = named_children(body).iter().all(|part| part.kind().ends_with("comment"));
    void && empty && lombok::annotated(context, member, "Synchronized")
}

/// The first value of a `void` method whose body is only followed objects and calls changing them, with the
/// conditions and counting loops around them.
fn only_useless<'a>(
    context: &Context<'a>,
    member: Node<'a>,
    body: Node<'a>,
    useless: &[Useless<'a>],
) -> Option<Node<'a>> {
    let void = member
        .child_by_field_name("type")
        .is_some_and(|written| written.kind() == "void_type");
    if member.kind() != "method_declaration" || !void || crate::java::helpers::has_modifier(member, "synchronized") {
        return None;
    }
    if useless.is_empty() || useless.iter().any(|found| found.array || !found.medium) {
        return None;
    }
    let statements: Vec<Node> = named_children(body)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let first = statements
        .first()
        .filter(|first| first.kind() == "local_variable_declaration")?;
    if !statements.iter().all(|statement| plain(context, *statement, useless)) {
        return None;
    }
    children(*first)
        .into_iter()
        .find(|part| part.kind() == "variable_declarator")?
        .child_by_field_name("value")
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
        "local_variable_declaration" => children(statement)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator")
            .all(|declarator| {
                let name = declarator.child_by_field_name("name").map(|name| context.text(name));
                useless.iter().any(|found| {
                    Some(found.name.as_str()) == name
                        && declarator
                            .child_by_field_name("value")
                            .is_some_and(|value| value.id() == found.value.id())
                })
            }),
        "expression_statement" => {
            let call = named_children(statement)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"));
            call.is_some_and(|call| {
                let mine = useless
                    .iter()
                    .any(|found| found.uses.iter().any(|used| used.id() == call.id()));
                mine && mutates(context, call) && call.child_by_field_name("arguments").is_none_or(simple)
            })
        }
        "return_statement" => named_children(statement)
            .iter()
            .all(|part| part.kind().ends_with("comment")),
        "block" => named_children(statement)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .all(|part| plain(context, part, useless)),
        "if_statement" => {
            let condition = statement.child_by_field_name("condition");
            condition.is_some_and(simple)
                && inner(statement.child_by_field_name("consequence"))
                && inner(statement.child_by_field_name("alternative"))
        }
        "for_statement" => {
            let counter = |part: Option<Node>| part.is_none_or(simple);
            let init = statement.child_by_field_name("init");
            let ints = init.is_none_or(|init| {
                init.kind() == "local_variable_declaration"
                    && children(init).iter().any(|part| part.kind() == "integral_type")
                    && simple(init)
            });
            let update = statement.child_by_field_name("update");
            let counts = update.is_none_or(|update| {
                update.kind() == "update_expression" && children(update).iter().any(|part| part.kind() == "identifier")
            });
            ints && counts
                && counter(statement.child_by_field_name("condition"))
                && inner(statement.child_by_field_name("body"))
        }
        _ => false,
    }
}

//! RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED (DontIgnoreResultOfPutIfAbsent): the code drops the result of
//! `putIfAbsent` and then uses the value it passed in again, which is not the one in the map when another thread
//! was first.
//!
//! As measured: the call is `putIfAbsent` made on a subtype of `ConcurrentMap` (not on a `HashMap` or a plain
//! `Map`), as a statement, and its value argument is a local or a parameter, through parentheses and casts (not a
//! field, a `new`, a constant or a conditional). Nothing in a lambda body. The value counts as reused when the
//! variable, or a local copied from it or into it, is read again later: after the call, or in the next round of a
//! loop the call is in. A write that always runs before the next read ends it, so do code that cannot be reached
//! from the call (the other arm of an `if` or `switch`, anything after a `return` or `throw` of the same block).
//! The message names the variable the value was first held in (`w = v` names `v`) and the compiled method; one
//! finding per compiled method and variable, on the first call's line. The place is the variable under the
//! called method (`ConcurrentMap.putIfAbsent(Object, Object)#v`).
//!
//! SpotBugs gives the priority from the value's type, the declared type of a parameter, the type of the last
//! straight-line value a local was given: 1 for an array, a collection or map, and a class with a field that holds
//! one (or a `StringBuilder` or an atomic); 2 for an interface or an abstract class, and a class with a non-final
//! field; 3 otherwise, which a `-medium` run does not report. The fields counted are the type's own, none
//! inherited, and an enum or a record is 3. JDK classes are told by name (`jdk_priority`): the measured ones, and
//! 3 for the rest.
use super::super::{Context, names, place, returns};
use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{ancestor, named_children, parent, walk};
use crate::java::types::expr::Binding;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{Type, flag};
use std::collections::HashSet;
use tree_sitter::Node;

pub const PUT_IF_ABSENT: &str = "RV_RETURN_VALUE_OF_PUTIFABSENT_IGNORED";

const MAP: &str = "java.util.concurrent.ConcurrentMap";
const JUMPS: &[&str] = &[
    "return_statement",
    "throw_statement",
    "break_statement",
    "continue_statement",
];
const LOOPS: &[&str] = &[
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
];
const SCOPES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "static_initializer",
    "field_declaration",
    "lambda_expression",
];
const PARAMETER_HOLDERS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "catch_clause",
    "lambda_expression",
];
const HOLDERS: &[&str] = &[
    "block",
    "constructor_body",
    "for_statement",
    "enhanced_for_statement",
    "switch_block_statement_group",
    "try_with_resources_statement",
    "switch_rule",
];

/// JDK classes whose own fields SpotBugs counted as mutable (priority 1), as non-final (2), and as neither (3).
const JDK_HIGH: &[&str] = &[
    "java.util.Date",
    "java.util.Calendar",
    "java.util.Random",
    "java.lang.Throwable",
    "java.io.Writer",
    "java.lang.Class",
    "java.util.Locale",
    "java.util.BitSet",
    "java.util.regex.Pattern",
    "java.lang.reflect.Method",
    "java.lang.ClassLoader",
    "java.lang.Thread",
];
const JDK_MEDIUM: &[&str] = &[
    "java.lang.StringBuffer",
    "java.net.URL",
    "java.math.BigDecimal",
    "java.io.File",
];

fn unwrapped(node: Node) -> Node {
    let mut node = node;
    while matches!(node.kind(), "parenthesized_expression" | "cast_expression") {
        let inner = if node.kind() == "cast_expression" {
            node.child_by_field_name("value")
        } else {
            named_children(node)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
        };
        match inner {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

fn contains(outer: Node, inner: Node) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

/// The code javac compiles the call into: the method, constructor or initializer around it, none for a lambda body.
fn callable(node: Node) -> Option<Node> {
    let mut current = parent(node);
    while let Some(at) = current {
        if SCOPES.contains(&at.kind()) {
            return (at.kind() != "lambda_expression").then_some(at);
        }
        if at.kind() == "block" && parent(at).is_some_and(|holder| holder.kind() == "class_body") {
            return Some(at);
        }
        current = parent(at);
    }
    None
}

/// The local or parameter declaration of `name` that `usage` sees: the nearest one declared before it.
fn declaration<'t>(context: &Context, scope: Node<'t>, usage: Node<'t>, name: &str) -> Option<Node<'t>> {
    let mut best: Option<Node<'t>> = None;
    walk(scope, |node| {
        if node
            .child_by_field_name("name")
            .is_none_or(|found| context.text(found) != name)
            || node.start_byte() > usage.start_byte()
        {
            return;
        }
        let visible = match node.kind() {
            "variable_declarator"
                if parent(node).is_some_and(|declaration| declaration.kind() == "local_variable_declaration") =>
            {
                ancestor(node, HOLDERS).is_some_and(|holder| contains(holder, usage))
            }
            "formal_parameter" | "catch_formal_parameter" => {
                ancestor(node, PARAMETER_HOLDERS).is_some_and(|holder| contains(holder, usage))
            }
            "enhanced_for_statement" => contains(node, usage),
            _ => false,
        };
        if visible && best.is_none_or(|old| node.start_byte() >= old.start_byte()) {
            best = Some(node);
        }
    });
    best
}

/// The declaration a copy chain (`List w = v;`) starts from.
fn root_of<'t>(context: &Context, scope: Node<'t>, declared: Node<'t>) -> Node<'t> {
    let mut at = declared;
    for _ in 0..8 {
        let Some(from) = (at.kind() == "variable_declarator")
            .then(|| at.child_by_field_name("value"))
            .flatten()
            .map(unwrapped)
            .filter(|from| from.kind() == "identifier")
        else {
            break;
        };
        match declaration(context, scope, from, context.text(from)) {
            Some(next) if next.id() != at.id() => at = next,
            _ => break,
        }
    }
    at
}

fn name_of(context: &Context, declared: Node<'_>) -> String {
    declared
        .child_by_field_name("name")
        .map_or_default(|name| context.text(name).to_string())
}

/// Whether the value type has a field that holds a mutable container.
fn container(index: &TypeIndex, kind: &Type) -> bool {
    match kind {
        Type::Array(_) => true,
        Type::Class(name, _) => {
            let name = name.split('&').next().unwrap_or(name);
            [
                "java.util.Collection",
                "java.util.Map",
                "java.lang.StringBuilder",
                "java.lang.StringBuffer",
            ]
            .iter()
            .any(|of| index.is_subtype(name, of))
                || name.starts_with("java.util.concurrent.atomic.")
        }
        _ => false,
    }
}

fn jdk_priority(index: &TypeIndex, name: &str, interface: bool, flags: u32) -> u8 {
    let held = ["java.util.Collection", "java.util.Map", "java.util.Iterator"]
        .iter()
        .any(|of| index.is_subtype(name, of))
        || name.starts_with("java.util.concurrent.");
    if held || JDK_HIGH.contains(&name) {
        1
    } else if interface || flags & flag::ABSTRACT != 0 || JDK_MEDIUM.contains(&name) {
        2
    } else {
        3
    }
}

/// SpotBugs' priority for a finding whose value has this type.
fn priority(index: &TypeIndex, kind: &Type) -> u8 {
    let name = match kind {
        Type::Array(_) => return 1,
        Type::Class(name, _) => name.split('&').next().unwrap_or(name),
        _ => return 3,
    };
    let Some(info) = index.get(name) else { return 3 };
    if info.flags & (flag::ENUM | flag::RECORD) != 0 {
        return 3;
    }
    if name.starts_with("java.") || name.starts_with("javax.") {
        return jdk_priority(index, name, info.is_interface, info.flags);
    }
    let own: Vec<_> = info
        .fields
        .iter()
        .filter(|field| field.flags & flag::STATIC == 0)
        .collect();
    if own.iter().any(|field| container(index, &field.kind)) {
        1
    } else if info.is_interface
        || info.flags & flag::ABSTRACT != 0
        || own.iter().any(|field| field.flags & flag::FINAL == 0)
    {
        2
    } else {
        3
    }
}

/// The type the value has where the call passes it: a cast's type, the type of the last value a local was given
/// by a statement that runs on the way to the call, otherwise the declared type.
fn value_type<'t>(
    context: &Context<'t>,
    scope: Node<'t>,
    argument: Node<'t>,
    ident: Node<'t>,
    declared: Node<'t>,
) -> Option<Type> {
    if (argument.kind() == "cast_expression"
        || parent(argument).is_some_and(|up| up.kind() == "parenthesized_expression") && argument.id() != ident.id())
        && let Some(kind) = context.resolver.type_of(argument)
    {
        return Some(kind.erased());
    }
    let name = context.text(ident);
    let Some(Binding::Local(found)) = context.resolver.binding(ident, name) else {
        return None;
    };
    let mut last: Option<(usize, Node<'t>, Node<'t>)> = None;
    let mut note = |at: Node<'t>, value: Node<'t>, statement: Option<Node<'t>>| {
        let Some(statement) = statement else { return };
        let straight = parent(statement)
            .is_some_and(|block| matches!(block.kind(), "block" | "constructor_body") && contains(block, ident));
        if straight && statement.end_byte() <= argument.start_byte() && last.is_none_or(|old| at.start_byte() >= old.0)
        {
            last = Some((at.start_byte(), value, statement));
        }
    };
    walk(scope, |node| match node.kind() {
        "variable_declarator" if node.id() == declared.id() => {
            if let Some(value) = node.child_by_field_name("value") {
                note(node, value, parent(node));
            }
        }
        "assignment_expression" => {
            let left = node
                .child_by_field_name("left")
                .filter(|left| left.kind() == "identifier" && context.text(*left) == name);
            let plain = node
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "=");
            if let (Some(left), true, Some(value)) = (left, plain, node.child_by_field_name("right"))
                && declaration(context, scope, left, name).is_some_and(|same| same.id() == declared.id())
            {
                note(node, value, parent(node));
            }
        }
        _ => {}
    });
    match last {
        Some((_, value, _)) => context.resolver.type_of(value).map(|kind| kind.erased()).or(found),
        None => found,
    }
}

/// Whether the code at `read` cannot run after the call because they are in different arms.
fn apart(call: Node, read: Node) -> bool {
    let mut at = parent(call);
    let mut inner = call;
    while let Some(holder) = at {
        let arms = match holder.kind() {
            "if_statement" => [
                holder.child_by_field_name("consequence"),
                holder.child_by_field_name("alternative"),
            ],
            "ternary_expression" => [
                holder.child_by_field_name("consequence"),
                holder.child_by_field_name("alternative"),
            ],
            _ => [None, None],
        };
        if let [Some(first), Some(second)] = arms
            && ((contains(first, inner) && contains(second, read))
                || (contains(second, inner) && contains(first, read)))
        {
            return true;
        }
        if matches!(holder.kind(), "switch_block_statement_group" | "switch_rule")
            && contains(holder, inner)
            && !contains(holder, read)
        {
            let last = code_children(holder).last().copied();
            if holder.kind() == "switch_rule" || last.is_some_and(|last| JUMPS.contains(&last.kind())) {
                return true;
            }
        }
        inner = holder;
        at = parent(holder);
    }
    false
}

/// Whether the variable of `root` is read again after `call`, with the loop and arm rules of the module doc.
fn reused<'t>(context: &Context<'t>, scope: Node<'t>, call: Node<'t>, root: Node<'t>) -> bool {
    let statement = ancestor(call, &["expression_statement"])
        .filter(|statement| contains(scope, *statement))
        .unwrap_or(call);
    let seen = uses(context, scope, root);
    let around = Around::of(scope, statement);
    let level = |node: Node| {
        parent(node)
            .filter(|block| matches!(block.kind(), "block" | "constructor_body"))
            .is_some_and(|block| contains(block, call))
    };
    for (node, write) in seen
        .iter()
        .filter(|(node, _)| node.start_byte() >= statement.end_byte() && node.start_byte() < around.limit)
    {
        if *write {
            let own = ancestor(*node, &["expression_statement"]);
            if own.is_some_and(level) {
                return false;
            }
        } else if !apart(call, *node) {
            return true;
        }
    }
    let loop_writes = |holder: Node| seen.iter().any(|(node, write)| *write && contains(holder, *node));
    around
        .round
        .is_some_and(|holder| !around.leaves && root.start_byte() < holder.start_byte() && !loop_writes(holder))
}

/// The names of the variable `root` declares and of the variables that copy it.
fn copies(context: &Context, scope: Node, root: Node) -> HashSet<String> {
    let mut group: HashSet<String> = HashSet::from([name_of(context, root)]);
    for _ in 0..3 {
        walk(scope, |node| {
            let copied = node.kind() == "variable_declarator"
                && node
                    .child_by_field_name("value")
                    .map(unwrapped)
                    .is_some_and(|from| from.kind() == "identifier" && group.contains(context.text(from)));
            if copied {
                group.insert(name_of(context, node));
            }
        });
    }
    group
}

/// The uses of a variable and its copies in source order, each with whether it is written there.
fn uses<'t>(context: &Context<'t>, scope: Node<'t>, root: Node<'t>) -> Vec<(Node<'t>, bool)> {
    let group = copies(context, scope, root);
    let mut seen: Vec<(Node, bool)> = Vec::new();
    walk(scope, |node| {
        if node.kind() == "identifier"
            && group.contains(context.text(node))
            && !only_named(node)
            && declaration(context, scope, node, context.text(node))
                .is_some_and(|found| root_of(context, scope, found).id() == root.id())
        {
            seen.push((node, is_replaced(context, node)));
        }
    });
    seen.sort_by_key(|(node, _)| node.start_byte());
    seen
}

fn is_field_of(holder: Node, key: &str, node: Node) -> bool {
    holder
        .child_by_field_name(key)
        .is_some_and(|part| part.id() == node.id())
}

/// Whether an identifier only names something: a method, a field, a declaration or a label.
fn only_named(node: Node) -> bool {
    parent(node).is_some_and(|up| match up.kind() {
        "scoped_identifier" => true,
        "field_access" => is_field_of(up, "field", node),
        "method_invocation"
        | "variable_declarator"
        | "formal_parameter"
        | "catch_formal_parameter"
        | "enhanced_for_statement"
        | "labeled_statement"
        | "method_reference" => is_field_of(up, "name", node),
        _ => false,
    })
}

/// Whether a plain `=` gives the variable another value.
fn is_replaced(context: &Context, node: Node) -> bool {
    parent(node).is_some_and(|up| {
        up.kind() == "assignment_expression"
            && is_field_of(up, "left", node)
            && up
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "=")
    })
}

/// The code around a statement, up to the first loop.
struct Around<'t> {
    /// Where the code that can run after the statement ends.
    limit: usize,
    /// A `return`, `throw` or `break` follows, so that the loop does not go round.
    leaves: bool,
    round: Option<Node<'t>>,
}

impl<'t> Around<'t> {
    fn of(scope: Node<'t>, statement: Node<'t>) -> Self {
        let mut around = Around {
            limit: usize::MAX,
            leaves: false,
            round: None,
        };
        let (mut inner, mut at) = (statement, parent(statement));
        while let Some(holder) = at.filter(|holder| holder.id() != scope.id()) {
            if matches!(
                holder.kind(),
                "block" | "constructor_body" | "switch_block_statement_group"
            ) {
                around.follow(holder, inner.end_byte());
            }
            if LOOPS.contains(&holder.kind()) {
                around.round = Some(holder);
                break;
            }
            inner = holder;
            at = parent(holder);
        }
        around
    }

    /// Notes the ways out that follow in a block.
    fn follow(&mut self, block: Node, from: usize) {
        for later in code_children(block)
            .into_iter()
            .filter(|later| later.start_byte() >= from)
        {
            match later.kind() {
                "return_statement" | "throw_statement" => {
                    self.limit = self.limit.min(later.end_byte());
                    self.leaves = true;
                }
                "break_statement" => self.leaves = true,
                _ => {}
            }
        }
    }
}

pub fn puts(context: &Context) {
    if !context.wants(&[PUT_IF_ABSENT]) {
        return;
    }
    let package = context.resolver.scope.package.clone();
    let index = context.resolver.index;
    let mut seen = HashSet::new();
    for dropped in returns::dropped_calls(context) {
        let call = &dropped.call;
        if dropped.node.kind() != "method_invocation"
            || call.method.name != "putIfAbsent"
            || call.method.is_static
            || call.method.parameters.len() != 2
        {
            continue;
        }
        let on = returns::made_on(context, call);
        let Some(scope) = callable(dropped.node).filter(|_| index.is_subtype(&on, MAP)) else {
            continue;
        };
        let Some(argument) = dropped
            .node
            .child_by_field_name("arguments")
            .map(code_children)
            .and_then(|arguments| arguments.get(1).copied())
        else {
            continue;
        };
        let ident = unwrapped(argument);
        if ident.kind() != "identifier"
            || !matches!(
                context.resolver.binding(ident, context.text(ident)),
                Some(Binding::Local(_))
            )
        {
            continue;
        }
        let Some(declared) = declaration(context, scope, ident, context.text(ident)) else {
            continue;
        };
        let root = root_of(context, scope, declared);
        let Some(kind) = value_type(context, scope, argument, ident, declared) else {
            continue;
        };
        let level = priority(index, &kind);
        if level > 2 || !reused(context, scope, dropped.node, root) {
            continue;
        }
        let variable = name_of(context, root);
        let binary = names::binary(context, &on);
        let listed = call
            .method
            .parameters
            .iter()
            .map(|kind| names::simple(context, kind))
            .collect::<Vec<_>>()
            .join(", ");
        let full = format!("{binary}.putIfAbsent({listed})");
        for label in &dropped.labels {
            if !seen.insert((label.clone(), variable.clone())) {
                continue;
            }
            let message = format!("Return value of putIfAbsent is ignored, but {variable} is reused in {label}");
            let symbol = format!("{}|{package}", place::variable(&full, &variable));
            context.report_listed(
                PUT_IF_ABSENT,
                dropped.node,
                dropped.line,
                message,
                symbol,
                level,
                vec![variable.clone(), label.clone()],
            );
        }
    }
}

//! ThrowingExceptions rebuilt from what SpotBugs 4.9.8 reports on test code. All three patterns are priority 3,
//! which nitpicker's runs keep for them (`low-priority.xml`).
//! - THROWS_METHOD_THROWS_RUNTIMEEXCEPTION: a `throw` whose value has the static type `RuntimeException` itself
//!   (a subclass is not reported; a type variable counts as its bound, a multi-catch parameter as the common
//!   supertype of its types, a local variable as the closest common superclass of the values stored in it, a
//!   conditional only when both branches are `RuntimeException`; code in the `catch` of a `try` whose block makes
//!   no code is left out by javac). Once per method of the class file and line: a lambda body is a method of its own,
//!   the code of instance initializers is in every constructor that does not call `this(...)`. Unless
//!   `--spotbugs-exact`, a `throw` of the parameter of an enclosing `catch` that nothing assigns is not reported.
//! - THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION / THROWS_METHOD_THROWS_CLAUSE_THROWABLE: a method or constructor
//!   whose `throws` clause names `Exception` or `Throwable` (a type variable there does not count), the first of the
//!   two it names; once per method, on its first line (0 without a body). Not reported when a supertype SpotBugs can
//!   load declares the method or constructor with the same type in its `throws` clause: a bare type variable there
//!   matches any type, a type without type arguments the erased type here, a type with type arguments nothing.
//!   Not reported either when the method's own code calls a method whose `throws` clause names the type (a type
//!   variable counts as its bound), a resource's `close()` included (and that of a Lombok `@Cleanup` local), other than through `super.`, `this(...)`,
//!   `super(...)` or `new` and outside a branch a constant condition rules out. Unless `--spotbugs-exact`, a method
//!   whose signature a contract fixes is not reported either (`contract`).
use super::super::classes::lines;
use super::super::idioms::Compiled;
use super::super::{Context, folds, lombok, place};
mod contract;

use crate::engine::source::{children, named_children, parent};
use crate::java::javac::locals as javac_locals;
use crate::java::types::expr::unwrap;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{Method, Type};
use std::collections::HashSet;
use tree_sitter::Node;

pub const RUNTIME: &str = "THROWS_METHOD_THROWS_RUNTIMEEXCEPTION";
pub const BASIC: &str = "THROWS_METHOD_THROWS_CLAUSE_BASIC_EXCEPTION";
pub const THROWABLE: &str = "THROWS_METHOD_THROWS_CLAUSE_THROWABLE";
const RUNTIME_CLASS: &str = "java.lang.RuntimeException";
const EXCEPTION_CLASS: &str = "java.lang.Exception";
const THROWABLE_CLASS: &str = "java.lang.Throwable";

pub fn check(context: &Context, own: &str, methods: &[Compiled]) {
    for method in methods {
        if context.wants(&[RUNTIME]) {
            thrown(context, method);
        }
        if context.wants(&[BASIC, THROWABLE])
            && matches!(method.member.kind(), "method_declaration" | "constructor_declaration")
        {
            clause(context, own, method);
        }
    }
}

/// Whether the value has the type `RuntimeException`: both branches of a conditional must have it, as SpotBugs
/// merges their types into the closest common one only when they are the same class.
fn runtime(context: &Context, method: &Compiled, value: Node) -> bool {
    let value = unwrap(value);
    if value.kind() == "ternary_expression" {
        let branches = [
            value.child_by_field_name("consequence"),
            value.child_by_field_name("alternative"),
        ];
        return branches
            .into_iter()
            .all(|branch| branch.is_some_and(|branch| runtime(context, method, branch)));
    }
    if let Some(stored) = stored(context, method, value) {
        return merged(context, &stored);
    }
    context
        .resolver
        .type_of(value)
        .is_some_and(|kind| kind.erased().name() == RUNTIME_CLASS)
}

/// The classes of the values stored in the local variable the identifier reads, `null` left out: SpotBugs follows
/// the class of what was stored, not the declared type.
fn stored(context: &Context, method: &Compiled, value: Node) -> Option<Vec<String>> {
    if value.kind() != "identifier" {
        return None;
    }
    let scopes = super::scopes(context);
    let name = context.text(value);
    let javac_locals::Found::Local(declarator) = javac_locals::declaration(context.resolver, scopes, value, name)?
    else {
        return None;
    };
    if declarator.kind() != "variable_declarator" {
        return None;
    }
    let mut values: Vec<Node> = declarator.child_by_field_name("value").into_iter().collect();
    for node in method
        .nodes
        .iter()
        .copied()
        .filter(|node| node.kind() == "assignment_expression")
    {
        let Some(left) = node
            .child_by_field_name("left")
            .filter(|left| left.kind() == "identifier" && context.text(*left) == name)
        else {
            continue;
        };
        if matches!(
            javac_locals::declaration(context.resolver, scopes, left, name),
            Some(javac_locals::Found::Local(found)) if found.id() == declarator.id()
        ) {
            values.extend(node.child_by_field_name("right"));
        }
    }
    let classes: Option<Vec<String>> = values
        .into_iter()
        .map(unwrap)
        .filter(|value| value.kind() != "null_literal")
        .map(|value| context.resolver.type_of(value).map(|kind| kind.erased().name()))
        .collect();
    classes.filter(|classes| !classes.is_empty())
}

/// Whether the classes merge into `RuntimeException`, their closest common superclass.
fn merged(context: &Context, classes: &[String]) -> bool {
    let index = context.resolver.index;
    let chain = |name: &str| index.superclasses_seen(name);
    let Some(first) = classes.first() else { return false };
    let common = chain(first)
        .into_iter()
        .find(|candidate| classes.iter().all(|other| chain(other).contains(candidate)));
    common.as_deref() == Some(RUNTIME_CLASS)
}

/// Whether the value is the parameter of an enclosing `catch` that nothing assigns: the method only passes on what
/// it was thrown.
fn rethrown(context: &Context, value: Node) -> bool {
    let value = unwrap(value);
    if value.kind() != "identifier" {
        return false;
    }
    let name = context.text(value);
    let mut current = parent(value);
    while let Some(node) = current {
        if node.kind() == "class_body" {
            return false;
        }
        let parameter = (node.kind() == "catch_clause")
            .then(|| {
                children(node)
                    .into_iter()
                    .find(|part| part.kind() == "catch_formal_parameter")
            })
            .flatten();
        if parameter
            .and_then(|parameter| parameter.child_by_field_name("name"))
            .is_some_and(|parameter| context.text(parameter) == name)
        {
            let mut assigned = false;
            crate::engine::source::walk(node, |part| {
                let target = (part.kind() == "assignment_expression")
                    .then(|| part.child_by_field_name("left"))
                    .flatten();
                assigned |= target.is_some_and(|target| target.kind() == "identifier" && context.text(target) == name);
            });
            return !assigned;
        }
        current = parent(node);
    }
    false
}

/// Whether the statement is in a `catch` of a `try` whose block makes no code, which javac leaves out.
fn dead(context: &Context, statement: Node) -> bool {
    let mut current = parent(statement);
    while let Some(node) = current {
        if node.kind() == "catch_clause" && parent(node).is_some_and(|holder| holder.kind() == "try_statement") {
            let block = parent(node).and_then(|holder| holder.child_by_field_name("body"));
            if block.is_some_and(|block| lines::statement_start(context, block).is_none()) {
                return true;
            }
        }
        if matches!(
            node.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body"
        ) {
            return false;
        }
        current = parent(node);
    }
    false
}

fn thrown(context: &Context, method: &Compiled) {
    let mut lines = HashSet::new();
    for statement in method
        .nodes
        .iter()
        .copied()
        .filter(|node| node.kind() == "throw_statement")
    {
        let Some(value) = statement.named_child(0) else {
            continue;
        };
        let runtime = runtime(context, method, value)
            && !dead(context, statement)
            && !(super::super::hardened() && rethrown(context, value));
        let line = context.line(statement);
        if runtime && lines.insert(line) {
            let message = "Method intentionally throws RuntimeException.".to_string();
            context.report_placed(RUNTIME, statement, line, message, place::function(&method.label), 3);
        }
    }
}

/// The first of `Exception` and `Throwable` the `throws` clause names.
fn listed(context: &Context, declaration: Node) -> Option<(&'static str, &'static str)> {
    let clause = children(declaration).into_iter().find(|part| part.kind() == "throws")?;
    let written = named_children(clause)
        .into_iter()
        .filter(|written| !matches!(context.resolver.generic_type_node(*written), Some(Type::Variable(_))));
    written.into_iter().find_map(
        |written| match context.resolver.type_node(written)?.erased().name().as_str() {
            EXCEPTION_CLASS => Some((BASIC, EXCEPTION_CLASS)),
            THROWABLE_CLASS => Some((THROWABLE, THROWABLE_CLASS)),
            _ => None,
        },
    )
}

fn clause(context: &Context, own: &str, method: &Compiled) {
    let declaration = method.member;
    let Some((pattern, class)) = listed(context, declaration) else {
        return;
    };
    if inherited(context, own, declaration, class)
        || calls_throwing(context, method, class)
        || super::super::hardened() && contract::fixed(context, method)
    {
        return;
    }
    let line = if declaration.kind() == "constructor_declaration" {
        lines::constructor_start(context, declaration)
    } else {
        lines::method_start(context, declaration)
    };
    let message = if pattern == BASIC {
        "Method lists Exception in its throws clause, but it could be more specific."
    } else {
        "Method lists Throwable in its throws clause, but it could be more specific."
    };
    context.report_placed(
        pattern,
        declaration,
        line.unwrap_or(0),
        message.to_string(),
        place::function(&method.label),
        3,
    );
}

fn same(theirs: &Type, ours: &Type) -> bool {
    matches!(theirs, Type::Variable(_)) || plain(theirs) && *theirs == ours.erased()
}

fn plain(kind: &Type) -> bool {
    match kind {
        Type::Primitive(_) => true,
        Type::Class(_, arguments) => arguments.is_empty(),
        Type::Array(element) => plain(element),
        _ => false,
    }
}

/// Whether a supertype declares the method with the same type in its `throws` clause.
fn inherited(context: &Context, own: &str, declaration: Node, class: &str) -> bool {
    let resolver = context.resolver;
    let index = resolver.index;
    let constructor = declaration.kind() == "constructor_declaration";
    let Some(name) = declaration
        .child_by_field_name("name")
        .map(|name| if constructor { "<init>" } else { context.text(name) })
    else {
        return false;
    };
    let (ours, _, _) = resolver.parameters(declaration.child_by_field_name("parameters"));
    let returned = declaration
        .child_by_field_name("type")
        .and_then(|written| resolver.generic_type_node(written));
    let extra = declaration
        .child_by_field_name("dimensions")
        .map_or(0, |found| context.text(found).matches('[').count());
    let returned = returned.map(|kind| (0..extra).fold(kind, |kind, _| Type::Array(Box::new(kind))));
    let matching = |method: &Method| {
        method.name == name
            && method.parameters.len() == ours.len()
            && method
                .generic_parameters
                .iter()
                .zip(&ours)
                .all(|(theirs, ours)| same(theirs, ours))
            && (constructor
                || returned
                    .as_ref()
                    .is_some_and(|returned| same(&method.generic_returns, returned)))
            && method.throws.iter().any(|thrown| thrown.erased().name() == class)
    };
    index
        .lineage_seen(own)
        .iter()
        .skip(1)
        .filter_map(|ancestor| index.get_seen(ancestor))
        .any(|info| info.methods.iter().any(matching))
}

/// Whether the method's own code calls, other than through `super.`, `this(...)`, `super(...)` or `new`, a method
/// whose `throws` clause names the class, a type variable counting as its bound; the `close()` of a resource too.
fn calls_throwing(context: &Context, method: &Compiled, class: &str) -> bool {
    let resolver = context.resolver;
    method.nodes.iter().any(|node| match node.kind() {
        "method_invocation" => {
            let through_super = node
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "super");
            !through_super
                && !skipped(context, *node)
                && resolver
                    .resolve_call(*node)
                    .is_some_and(|call| throwing(resolver.index, &call.declaring, &call.method, class))
        }
        "resource" => resource_close(context, *node)
            .is_some_and(|(declaring, close)| throwing(resolver.index, &declaring, &close, class)),
        "local_variable_declaration" if lombok::annotated(context, *node, "Cleanup") => {
            let closed = node
                .child_by_field_name("type")
                .and_then(|written| resolver.type_node(written))
                .and_then(|kind| close_of(context, &kind.erased().name()));
            closed.is_some_and(|(declaring, close)| throwing(resolver.index, &declaring, &close, class))
        }
        _ => false,
    })
}

fn resource_close(context: &Context, resource: Node) -> Option<(String, Method)> {
    let resolver = context.resolver;
    let kind = match resource.child_by_field_name("type") {
        Some(written) => resolver.type_node(written)?,
        None => resolver.type_of(resource.named_child(0)?)?,
    };
    close_of(context, &kind.erased().name())
}

fn close_of(context: &Context, class: &str) -> Option<(String, Method)> {
    let index = context.resolver.index;
    let lineage = index.lineage_seen(class);
    lineage.iter().find_map(|ancestor| {
        let info = index.get_seen(ancestor)?;
        let close = info
            .methods
            .iter()
            .find(|method| method.name == "close" && method.parameters.is_empty() && !method.is_static)?;
        Some((ancestor.clone(), close.clone()))
    })
}

fn throwing(index: &TypeIndex, declaring: &str, method: &Method, class: &str) -> bool {
    method.throws.iter().any(|thrown| {
        let erased = match thrown {
            Type::Variable(name) => method
                .type_parameters
                .iter()
                .position(|parameter| parameter == name)
                .and_then(|at| method.type_bounds.get(at).cloned())
                .or_else(|| {
                    index.get_seen(declaring).and_then(|info| {
                        info.type_parameters
                            .iter()
                            .find(|(parameter, _)| parameter == name)
                            .map(|(_, bound)| bound.clone())
                    })
                })
                .unwrap_or_else(|| Type::class(THROWABLE_CLASS)),
            other => other.erased(),
        };
        erased.name() == class
    })
}

/// Whether the node is in the branch of an `if` that a constant condition rules out, which javac leaves out.
fn skipped(context: &Context, node: Node) -> bool {
    let mut child = node;
    while let Some(holder) = parent(child) {
        if matches!(
            holder.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression" | "class_body"
        ) {
            return false;
        }
        if holder.kind() == "if_statement" {
            let fixed = folds::fixed(context, holder.child_by_field_name("condition"));
            let within = |field: &str| {
                holder
                    .child_by_field_name(field)
                    .is_some_and(|branch| branch.id() == child.id())
            };
            if fixed == Some(false) && within("consequence") || fixed == Some(true) && within("alternative") {
                return true;
            }
        }
        child = holder;
    }
    false
}

//! The fixes for a call whose result is dropped, shared by CheckReturnValue and FutureReturnValueIgnored.
use super::Context;
use super::fix_helpers::qualify_type;
use super::fixes::Fix;
use super::locale_fix::qualify_static_import;
use super::unused::dropped;
use super::vars::{Named, named};
use crate::engine::source::{children, named_children, parent};
use crate::java::helpers::declarators;
use crate::java::types::expr::Receiver;
use crate::java::types::model::Type;
use tree_sitter::Node;

/// The range of the statement a call is the whole of: an expression statement, or a slot of a `for` header.
fn statement(node: Node) -> Option<(usize, usize)> {
    let holder = parent(node)?;
    if holder.kind() == "expression_statement" {
        return Some((holder.start_byte(), holder.end_byte()));
    }
    (holder.kind() == "for_statement" && dropped(node).is_some_and(|place| place.id() == node.id()))
        .then(|| (node.start_byte(), node.end_byte()))
}

fn declares(context: &Context, holder: Node, name: &str) -> bool {
    let is = |part: Node| {
        part.child_by_field_name("name")
            .is_some_and(|written| context.text(written) == name)
    };
    match holder.kind() {
        "local_variable_declaration" | "field_declaration" => declarators(holder).into_iter().any(is),
        "formal_parameter" | "catch_formal_parameter" | "enhanced_for_statement" | "resource" => is(holder),
        _ => false,
    }
}

/// Whether a variable of that name is visible where the call is, the way `findAllIdents` sees it.
fn in_scope(context: &Context, at: Node, name: &str) -> bool {
    let index = context.resolver.index;
    for scope in std::iter::successors(parent(at), |each| parent(*each)) {
        let local = matches!(
            scope.kind(),
            "block" | "constructor_body" | "switch_block_statement_group" | "program" | "for_statement"
        );
        let found = match scope.kind() {
            _ if local => children(scope)
                .into_iter()
                .any(|part| part.end_byte() <= at.start_byte() && declares(context, part, name)),
            "catch_clause" => children(scope).into_iter().any(|part| declares(context, part, name)),
            "enhanced_for_statement" => declares(context, scope, name),
            "try_with_resources_statement" => scope.child_by_field_name("resources").is_some_and(|list| {
                named_children(list)
                    .into_iter()
                    .any(|part| declares(context, part, name))
            }),
            "lambda_expression" | "method_declaration" | "constructor_declaration" => {
                let list = scope.child_by_field_name("parameters");
                list.is_some_and(|list| {
                    (list.kind() == "identifier" && context.text(list) == name)
                        || named_children(list).into_iter().any(|part| {
                            declares(context, part, name) || (part.kind() == "identifier" && context.text(part) == name)
                        })
                })
            }
            "class_body" | "enum_body" | "interface_body" => {
                children(scope).into_iter().any(|part| declares(context, part, name))
            }
            _ => false,
        };
        if found {
            return true;
        }
        if matches!(
            scope.kind(),
            "class_declaration" | "enum_declaration" | "record_declaration" | "interface_declaration"
        ) {
            let class = crate::java::types::scope::declared_name(context.file, context.resolver.scope, scope);
            if class.is_some_and(|class| index.field(&class, name).is_some()) {
                return true;
            }
        }
    }
    false
}

fn unused_name(context: &Context, call: Node) -> Option<String> {
    std::iter::once("unused".to_string())
        .chain((2..10).map(|number| format!("unused{number}")))
        .find(|name| !in_scope(context, call, name))
}

/// A call or name that stands for the same value each time: Error Prone's `ConstantExpressions`.
pub fn constant(context: &Context, expression: Node) -> bool {
    super::already_pure::Constants::new(context)
        .expression(expression)
        .is_some()
}

/// Whether a call is written `X.super.m()`: the object is followed by a `super` token (a plain `super.m()` has `super` as its object).
fn qualified_super(call: Node) -> bool {
    let object = call.child_by_field_name("object").map(|object| object.id());
    call.kind() == "method_invocation"
        && children(call)
            .iter()
            .any(|part| part.kind() == "super" && Some(part.id()) != object)
}

/// The type `X.super` has: an interface `X` itself, or the superclass of the class `X` (the enclosing class for a plain
/// `super`), type arguments kept.
fn super_type(context: &Context, owner: &str) -> Option<Type> {
    let info = context.resolver.index.get(owner)?;
    let above = if info.is_interface {
        owner
    } else {
        info.superclass.as_deref()?
    };
    Some(
        info.generic_supers
            .iter()
            .find(|kind| kind.name() == above)
            .cloned()
            .unwrap_or_else(|| Type::class(above)),
    )
}

/// The leftmost name of a chain of calls, when it is a variable: `a` for `a.b().c()`. For `super.m()` and
/// `X.super.m()` the text that stands for the receiver, `super` and `X.super`.
fn root_assignable<'t>(context: &Context, call: Node<'t>) -> Option<(Node<'t>, String, Type)> {
    call.child_by_field_name("object")?;
    let mut current = call;
    let mut qualifier = None;
    while current.kind() == "method_invocation" {
        let object = current.child_by_field_name("object")?;
        if qualified_super(current) {
            qualifier = Some(object);
        }
        current = object;
    }
    if let Some(object) = qualifier {
        let Some(Receiver::Static(owner)) = context.resolver.receiver(object) else {
            return None;
        };
        return Some((
            object,
            format!("{}.super", context.text(object)),
            super_type(context, &owner)?,
        ));
    }
    if current.kind() == "super" {
        let owner = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, current)?;
        return Some((current, "super".to_string(), super_type(context, &owner)?));
    }
    if !matches!(current.kind(), "identifier" | "field_access")
        || context.text(current) == "this"
        || context.text(current).ends_with(".this")
    {
        return None;
    }
    match context.resolver.receiver(current)? {
        Receiver::Value(kind) if never_takes(context, &kind, call) => None,
        Receiver::Value(kind) => Some((
            current,
            context.text(current).to_string(),
            written_type(context, current).unwrap_or(kind),
        )),
        Receiver::Static(_) => None,
    }
}

/// Whether the class the called method declares to return is known not to go into the receiver's class, whatever the
/// type arguments. Asked before what is written for the receiver, which may take inference the engine does not model.
/// A method returning a type variable is left to the full comparison: the variable may stand for the receiver's type.
fn never_takes(context: &Context, receiver: &Type, call: Node) -> bool {
    let index = context.resolver.index;
    let returned = context
        .resolver
        .resolve_call(call)
        .map(|resolved| resolved.method.generic_returns.clone());
    let (Type::Class(to, _), Some(Type::Class(from, _))) = (receiver, returned) else {
        return false;
    };
    index.has(to) && index.complete(&from) && !index.is_subtype(&from, to)
}

/// Assignability that also compares type arguments: `Future<Void>` does not go into a `Future<String>`.
fn assignable(context: &Context, at: Node, from: &Type, to: &Type) -> bool {
    assignable_past(context, at, from, to, &mut Vec::new())
}

/// `assignable`, past the type variables whose bounds were already read: javac refuses bounds that go round, and
/// here such a variable stands for `Object`.
fn assignable_past(context: &Context, at: Node, from: &Type, to: &Type, replaced: &mut Vec<String>) -> bool {
    if matches!(to, Type::Wildcard) || matches!(from, Type::Wildcard) {
        return false;
    }
    if matches!(to, Type::Variable(_)) {
        return from == to;
    }
    if let Type::Variable(name) = from {
        if replaced.contains(name) {
            return to.name() == "java.lang.Object";
        }
        replaced.push(name.clone());
        // A variable that no declaration around the call names is the callee's own: javac infers it, usually to its
        // bound.
        let Some(declared) = crate::java::types::scope::type_parameter(context.file, at, name) else {
            return false;
        };
        let bound = Some(declared)
            .and_then(|parameter| {
                children(parameter)
                    .into_iter()
                    .find(|child| child.kind() == "type_bound")
            })
            .and_then(|bound| bound.named_child(0))
            .and_then(|bound| context.resolver.symbolic().type_node(bound));
        return bound.is_some_and(|bound| assignable_past(context, at, &bound, to, replaced))
            || to.name() == "java.lang.Object";
    }
    if !context.resolver.assignable(from, to, false) {
        return false;
    }
    let (Type::Class(_, _), Type::Class(target, wanted)) = (from, to) else {
        return true;
    };
    if wanted.is_empty() {
        return true;
    }
    let Some(given) = context
        .resolver
        .index
        .arguments_as(from, target)
        .filter(|given| given.len() == wanted.len())
    else {
        return true;
    };
    given.iter().zip(wanted).all(|(own, other)| {
        matches!(other, Type::Wildcard | Type::Variable(_))
            || matches!(own, Type::Wildcard | Type::Variable(_))
            || own == other
    })
}

/// The type a variable was declared with, a type variable kept as such.
fn written_type(context: &Context, name: Node) -> Option<Type> {
    if name.kind() == "identifier" {
        let symbolic = context.resolver.symbolic();
        let declared = match named(context, name) {
            Some(Named::Variable(declarator))
                if parent(declarator).is_some_and(|declaration| declaration.kind() != "field_declaration") =>
            {
                let declaration = parent(declarator)?;
                let inferred = declaration
                    .child_by_field_name("type")
                    .is_some_and(|kind| context.resolver.inferred_local(context.text(kind)));
                match declarator.child_by_field_name("value") {
                    Some(value) if inferred => Some(inferred_type(context, value)),
                    _ => symbolic.declared_type(declaration, Some(declarator)),
                }
            }
            Some(Named::Variable(_)) => None,
            Some(Named::Other(parameter)) if implicit(context, parameter) => {
                lambda_parameter(context, parameter).or_else(|| symbolic.declared_type(parameter, None))
            }
            Some(Named::Other(parameter)) => symbolic.declared_type(parameter, None),
            None => None,
        };
        if declared.is_some() {
            return declared;
        }
    }
    let field = if name.kind() == "field_access" {
        name.child_by_field_name("field")?
    } else {
        name
    };
    let object = name
        .child_by_field_name("object")
        .filter(|object| name.kind() == "field_access" && !matches!(object.kind(), "this" | "super"));
    if let Some(object) = object {
        let seen = match context.resolver.receiver(object) {
            Some(Receiver::Static(owner)) => Some(Type::class(&owner)),
            _ => context.resolver.symbolic().type_of(object),
        };
        let Some(Type::Class(owner, given)) = seen else {
            return Some(Type::Wildcard);
        };
        let index = context.resolver.index;
        let (declaring, field) = index.field(&owner, context.text(field))?;
        return Some(
            field
                .generic
                .substitute(&index.member_map(&Type::Class(owner, given), &declaring.name)),
        );
    }
    let owner = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, name)?;
    let index = context.resolver.index;
    let (declaring, field) = index.field(&owner, context.text(field))?;
    if declaring.name == owner {
        return Some(field.generic.clone());
    }
    let own = index.get(&owner).map_or_default(|info| {
        info.type_parameters
            .iter()
            .map(|(name, _)| Type::Variable(name.clone()))
            .collect()
    });
    Some(
        field
            .generic
            .substitute(&index.member_map(&Type::Class(owner, own), &declaring.name)),
    )
}

use super::kept_wildcards::{Walk, is_captured};

/// A lambda parameter without a written type: a bare name, or a `var` one.
fn implicit(context: &Context, parameter: Node) -> bool {
    match parameter.kind() {
        "identifier" => {
            parent(parameter).is_some_and(|holder| matches!(holder.kind(), "lambda_expression" | "inferred_parameters"))
        }
        "formal_parameter" => {
            parameter
                .child_by_field_name("type")
                .is_some_and(|kind| context.text(kind) == "var")
                && parent(parameter)
                    .and_then(parent)
                    .is_some_and(|holder| holder.kind() == "lambda_expression")
        }
        _ => false,
    }
}

thread_local! {
    static UNSURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the last `call_site_fixes` met a lambda parameter whose captured type depends on inference the engine does
/// not model: the check leaves the file to Error Prone then.
fn unsure_capture() -> bool {
    UNSURE.with(std::cell::Cell::get)
}

/// The type javac infers for an implicitly typed lambda parameter, where it is a type variable or a captured
/// wildcard: nothing but the parameter's own type goes back into it then.
fn lambda_parameter(context: &Context, parameter: Node) -> Option<Type> {
    let walk = Walk::new(context);
    let seen = walk.lambda_parameter(parameter);
    if walk.unsure.get() {
        UNSURE.with(|unsure| unsure.set(true));
        return Some(Type::Wildcard);
    }
    if seen.as_ref().is_some_and(is_captured) {
        return Some(Type::Wildcard);
    }
    if let Some(Type::Variable(name)) = &seen
        && crate::java::types::scope::type_parameter(context.file, parameter, name).is_some()
    {
        return seen;
    }
    let lambda =
        std::iter::successors(Some(parameter), |each| parent(*each)).find(|each| each.kind() == "lambda_expression")?;
    let list = lambda.child_by_field_name("parameters")?;
    let position = if list.kind() == "identifier" {
        0
    } else {
        named_children(list)
            .iter()
            .position(|part| part.id() == parameter.id())?
    };
    let target = context.resolver.symbolic().expected(lambda)?;
    let index = context.resolver.index;
    let (declaring, function) = index.functional_method(&target.name())?;
    let taken = function
        .generic_parameters
        .get(position)?
        .substitute(&index.member_map(&target, &declaring.name));
    let Type::Variable(name) = &taken else { return None };
    crate::java::types::scope::type_parameter(context.file, lambda, name).map(|_| taken.clone())
}

/// The type a `var` local takes from its value; a wildcard when the two resolvers disagree, as for a value whose type
/// javac takes from a captured wildcard.
fn inferred_type(context: &Context, value: Node) -> Type {
    if value.kind() == "object_creation_expression" && children(value).iter().any(|part| part.kind() == "class_body") {
        return Type::Wildcard;
    }
    match (
        context.resolver.symbolic().type_of(value),
        context.resolver.type_of(value),
    ) {
        (Some(kept @ Type::Variable(_)), _) => kept,
        (Some(kept), Some(plain)) if kept.erased() == plain.erased() => kept,
        _ => Type::Wildcard,
    }
}

/// The result of a call on a receiver typed by a type variable, read through the variable's bound as javac does.
fn variable_result(context: &Context, call: Node, name: &str) -> Option<Type> {
    let parameter = crate::java::types::scope::type_parameter(context.file, call, name)?;
    let bound = children(parameter)
        .into_iter()
        .find(|child| child.kind() == "type_bound")
        .and_then(|bound| bound.named_child(0))?;
    let bound = context.resolver.symbolic().type_node(bound)?;
    let resolved = context.resolver.resolve_call(call)?;
    let map = context.resolver.index.member_map(&bound, &resolved.declaring);
    Some(resolved.method.generic_returns.substitute(&map))
}

fn verify_fix(context: &Context, call: Node) -> Option<Fix> {
    let resolved = context.resolver.resolve_call(call)?;
    if !resolved.method.is_static || resolved.declaring != "org.mockito.Mockito" || resolved.method.name != "verify" {
        return None;
    }
    let argument = call
        .child_by_field_name("arguments")?
        .named_child(0)
        .filter(|argument| argument.kind() == "method_invocation")?;
    let object = argument.child_by_field_name("object")?;
    Some(
        Fix::new()
            .insert(object.end_byte(), ")")
            .delete(call.end_byte() - 1, call.end_byte()),
    )
}

fn has_is_true(context: &Context, kind: &Type) -> bool {
    matches!(kind, Type::Class(..))
        && context
            .resolver
            .index
            .methods(&kind.erased().name(), "isTrue")
            .iter()
            .any(|(_, method)| method.parameters.is_empty())
}

/// The fixes at the place of the call, in the order Error Prone offers them.
fn call_site_fixes(context: &Context, call: Node) -> Vec<Fix> {
    UNSURE.with(|unsure| unsure.set(false));
    let mut fixes = Vec::new();
    let result = context.resolver.type_of(call);
    let is_call = call.kind() == "method_invocation";
    if is_call {
        fixes.extend(verify_fix(context, call));
    }
    let mut blanket = true;
    if result == Some(Type::Primitive("boolean")) {
        let mut fix = Fix::new();
        if context.test_only() {
            let name = qualify_static_import(context, call, "com.google.common.truth.Truth.assertThat", &mut fix);
            fixes.push(
                fix.insert(call.start_byte(), format!("{name}("))
                    .insert(call.end_byte(), ").isTrue()"),
            );
        } else {
            let name = qualify_static_import(context, call, "com.google.common.base.Verify.verify", &mut fix);
            fixes.push(
                fix.insert(call.start_byte(), format!("{name}("))
                    .insert(call.end_byte(), ")"),
            );
        }
    } else if result.as_ref().is_some_and(|kind| has_is_true(context, kind)) {
        fixes.push(Fix::new().insert(call.end_byte(), ".isTrue()"));
        blanket = false;
    }
    if let (true, Some((root, root_text, held)), Some(result)) =
        (is_call, root_assignable(context, call), result.as_ref())
    {
        let direct = call
            .child_by_field_name("object")
            .is_some_and(|object| object.id() == root.id());
        let kept = match &held {
            Type::Variable(name) => variable_result(context, call, name),
            Type::Class(..) if direct && held.mentions_variable() => {
                context.resolver.resolve_call(call).map(|resolved| {
                    resolved
                        .method
                        .generic_returns
                        .substitute(&context.resolver.index.member_map(&held, &resolved.declaring))
                })
            }
            _ => None,
        };
        let from = kept.as_ref().unwrap_or(result);
        // A result typed by the callee's own type parameter is inferred by javac, never the receiver's variable of that name.
        let own = matches!(
            from,
            Type::Variable(name)
                if context
                    .resolver
                    .resolve_call(call)
                    .is_some_and(|resolved| resolved.method.type_parameters.contains(name))
        );
        if !own && assignable(context, call, from, &held) {
            fixes.push(Fix::new().insert(call.start_byte(), format!("{root_text} = ")));
        }
    }
    let place = statement(call);
    if let (Some((start, _)), true) = (place, blanket)
        && !constant(context, call)
        && let Some(name) = unused_name(context, call)
    {
        fixes.push(Fix::new().insert(start, format!("var {name} = ")));
    }
    if let (Some((start, end)), true) = (place, blanket) {
        fixes.push(Fix::new().delete(start, end));
    }
    fixes
}

/// Reports a dropped result with `leading` and the fixes at the place of the call, or leaves the check in the file to
/// Error Prone when those depend on a capture the engine cannot tell.
pub fn report_dropped(
    context: &Context,
    check: &'static str,
    node: Node,
    at: usize,
    message: &str,
    mut leading: Vec<Fix>,
) {
    leading.extend(call_site_fixes(context, node));
    if unsure_capture() {
        context.hand_back(check, node);
    } else {
        context.report_fixed(check, node, at, message, &leading);
    }
}

/// `@CanIgnoreReturnValue` on the method that is called, when it is declared in this file.
pub fn declaration_fix(context: &Context, class: &str, method: &crate::java::types::model::Method) -> Fix {
    let scopes = &context.scopes;
    let mut candidates: Vec<_> = scopes
        .methods(&method.name)
        .iter()
        .chain(scopes.constructors())
        .copied()
        .collect();
    candidates.sort_by_key(Node::start_byte);
    let same = |part: &tree_sitter::Node| {
        let declared = super::hierarchy::declared_method(context, *part);
        declared.is_some_and(|(origin, own)| {
            origin.name == class && own.name == method.name && own.parameters == method.parameters
        })
    };
    let found = candidates.into_iter().find(same);
    let Some(declaration) = found else { return Fix::new() };
    let mut fix = Fix::new();
    let name = qualify_type(
        context,
        declaration,
        "com.google.errorprone.annotations.CanIgnoreReturnValue",
        &mut fix,
    );
    fix = fix.insert(declaration.start_byte(), format!("@{name} "));
    let annotations = crate::java::helpers::modifiers(declaration).map_or_default(children);
    for annotation in annotations
        .into_iter()
        .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation"))
    {
        if annotation
            .child_by_field_name("name")
            .is_some_and(|written| context.text(written).rsplit('.').next() == Some("CheckReturnValue"))
        {
            fix = fix.delete(annotation.start_byte(), annotation.end_byte());
        }
    }
    fix
}

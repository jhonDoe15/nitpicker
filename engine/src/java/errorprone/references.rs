//! Checks on method references: ones that only repeat a functional interface value, and ones that are ambiguous.
use super::Context;
use super::fixes::Fix;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::Up;
use crate::engine::source::{children, named_children};
use crate::java::helpers::has_modifier;
use crate::java::types::expr::Receiver;
use crate::java::types::model::Type;
use crate::java::types::model::mentions;
use tree_sitter::Node;

const UNNECESSARY: &str = "This method reference is unnecessary, and can be replaced with the variable itself.";

/// Methods known to delegate to the abstract method of a functional interface: method, receiver class, target class.
const KNOWN_ALIASES: &[(&str, &str, &str)] = &[
    (
        "apply",
        "com.google.common.base.Predicate",
        "java.util.function.Predicate",
    ),
    (
        "convert",
        "com.google.common.base.Converter",
        "com.google.common.base.Function",
    ),
    (
        "contains",
        "com.google.common.collect.Range",
        "com.google.common.base.Predicate",
    ),
];

pub fn unnecessary_method_reference(context: &Context, node: Node) {
    if node.tag() != "method_reference" {
        return;
    }
    let parts = children(node);
    let (Some(receiver), Some(name)) = (parts.first().copied(), parts.last().copied()) else {
        return;
    };
    if context.text(name) == "new"
        || receiver.kind() == "super"
        || receiver.kind().ends_with("type") && receiver.kind() != "type_identifier"
    {
        return;
    }
    let Some(Type::Class(target, target_arguments)) = context.resolver.expected(node) else {
        return;
    };
    let Some(target_info) = context.resolver.index.get(&target) else {
        return;
    };
    let receiver_type = match context.resolver.receiver(receiver) {
        Some(Receiver::Value(Type::Class(owner, arguments))) => {
            if owner == target && invariant_clash(&arguments, &target_arguments) {
                return;
            }
            // javac tests `isSubtype(receiver, inferredTarget)` with type arguments, so a parameter that fixes an argument
            // exactly (or with a wildcard bound) can make the receiver an unrelated type even though the classes match.
            if captured_target(context, node) {
                return;
            }
            if let Some(written) = written_arguments(context, node) {
                if !arguments_fit(
                    context,
                    &Type::Class(owner.clone(), arguments.clone()),
                    &target,
                    &target_arguments,
                    &written,
                ) {
                    return;
                }
                if written.contains(&Written::ExactWildcard) && !wildcards_where_written(context, receiver, &written) {
                    return;
                }
            }
            owner
        }
        Some(Receiver::Static(owner)) => owner,
        _ => return,
    };
    if !context.resolver.index.is_subtype(&receiver_type, &target) {
        return;
    }
    let Some((declaring, functional)) = context.resolver.index.functional_method(&target) else {
        return;
    };
    let map = context
        .resolver
        .index
        .member_map(&Type::class(&target), &declaring.name);
    let taken: Vec<Type> = functional
        .generic_parameters
        .iter()
        .map(|kind| kind.substitute(&map))
        .collect();
    let referenced = context.resolver.reference_method(node, &taken);
    let mut direct = false;
    if let Some((_, owner, method, _)) = referenced {
        let same = |other: &crate::java::types::model::Method| {
            other.name == method.name && other.parameters == method.parameters
        };
        let abstract_here = target_info.methods.iter().any(|member| member.is_abstract);
        direct = if owner.name == target {
            // Error Prone asks whether the method overrides a member of the target type, and javac counts a method as
            // overriding itself; that lookup stops only when the target is the type its class declares, which a
            // generic class never is: then any abstract member of the target class will do.
            let generic = !method.is_static && !target_info.type_parameters.is_empty() && abstract_here;
            generic
                || target_info
                    .methods
                    .iter()
                    .any(|member| member.is_abstract && same(member))
        } else {
            !method.is_static
                && abstract_here
                && target_info
                    .methods
                    .iter()
                    .any(|member| !member.is_static && same(member))
        };
    }
    let alias = || {
        let called = context.text(name);
        KNOWN_ALIASES.iter().any(|(method, owner, wanted)| {
            *method == called
                && context.resolver.index.is_subtype(&receiver_type, owner)
                && context.resolver.index.is_subtype(wanted, &target)
        })
    };
    if !direct && !alias() {
        return;
    }
    let fix = Fix::replace(receiver.end_byte(), node.end_byte(), "");
    context.report_fixed(
        "UnnecessaryMethodReference",
        node,
        node.start_byte(),
        UNNECESSARY,
        &[fix],
    );
}

/// Type arguments of the same class with different arguments of their own are not related: generics are invariant.
fn invariant_clash(receiver: &[Type], target: &[Type]) -> bool {
    receiver.len() == target.len()
        && receiver.iter().zip(target).any(|pair| match pair {
            (Type::Class(a, left), Type::Class(b, right)) => {
                a == b && !left.is_empty() && !right.is_empty() && left != right
            }
            _ => false,
        })
}

/// How one top-level type argument of a formal parameter is written.
#[derive(Clone, Copy, PartialEq)]
enum Written {
    Any,
    Extends,
    Super,
    Exact,
    /// Written exactly with a wildcard inside (`Iterator<? extends U>`): only an argument with a wildcard there fits.
    ExactWildcard,
}

/// How each top-level type argument of the formal parameter that takes `node` is written, when `node` is a call argument.
fn written_arguments(context: &Context, node: Node) -> Option<Vec<Written>> {
    let mut at = node;
    let mut list = at.up()?;
    while list.kind() == "parenthesized_expression" {
        at = list;
        list = at.up()?;
    }
    if list.kind() != "argument_list" {
        return None;
    }
    let call = list.up()?;
    let method = match call.kind() {
        "method_invocation" => context.resolver.resolve_call(call)?.method,
        "object_creation_expression" => context.resolver.resolve_constructor(call)?.method,
        _ => return None,
    };
    if method.shown.is_empty() {
        return None;
    }
    let position = named_children(list)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .position(|part| part.id() == at.id())?;
    let parameters = split_top(&method.shown, 0);
    let parameter = parameters.get(position.min(parameters.len().checked_sub(1)?))?.trim();
    let mut parameter = parameter.strip_suffix("...").unwrap_or(parameter).trim();
    while parameter.starts_with('@') {
        parameter = parameter.split_once(' ').map_or("", |(_, rest)| rest.trim_start());
    }
    let inner = &parameter[parameter.find('<')? + 1..parameter.rfind('>')?];
    Some(
        split_top(inner, 0)
            .into_iter()
            .map(|argument| {
                let argument = argument.trim();
                if argument == "?" {
                    Written::Any
                } else if argument.starts_with("? extends ") {
                    Written::Extends
                } else if argument.starts_with("? super ") {
                    Written::Super
                } else if argument.contains('?') {
                    Written::ExactWildcard
                } else {
                    Written::Exact
                }
            })
            .collect(),
    )
}

/// Whether `node` is an argument of a call on a value whose type has a wildcard argument, to a parameter whose type
/// names a type variable of that value's class: javac captures the wildcard, so the target type holds a fresh type.
fn captured_target(context: &Context, node: Node) -> bool {
    let mut at = node;
    let Some(mut list) = at.up() else { return false };
    while list.kind() == "parenthesized_expression" {
        at = list;
        let Some(up) = at.up() else { return false };
        list = up;
    }
    let Some(call) = list
        .up()
        .filter(|call| list.kind() == "argument_list" && call.kind() == "method_invocation")
    else {
        return false;
    };
    let Some(object) = call.child_by_field_name("object") else {
        return false;
    };
    let Some(declared) = declared_with_wildcard(context, object) else {
        return false;
    };
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return false;
    };
    let Some(position) = named_children(list)
        .into_iter()
        .filter(|part| !part.kind().ends_with("comment"))
        .position(|part| part.id() == at.id())
    else {
        return false;
    };
    let generic = &resolved.method.generic_parameters;
    let Some(formal) = generic.get(position.min(generic.len().saturating_sub(1))) else {
        return false;
    };
    if !class_variable(formal, &resolved.method.type_parameters) {
        return false;
    }
    captured_variables(context, declared, &resolved.declaring)
        .is_none_or(|captured| captured.iter().any(|name| mentions(formal, name)))
}

/// The type variables of `declaring` that a wildcard argument of the receiver's declared type stands for; `None` when
/// the receiver's class is not the declaring class.
fn captured_variables(context: &Context, declared: Node, declaring: &str) -> Option<Vec<String>> {
    let Some(Type::Class(name, _)) = context.resolver.type_node(declared) else {
        return None;
    };
    let info = context.resolver.index.get(&name).filter(|_| name == declaring)?;
    let arguments: Vec<Node> = named_children(declared)
        .into_iter()
        .filter(|part| part.kind() == "type_arguments")
        .flat_map(named_children)
        .collect();
    if info.type_parameters.len() != arguments.len() {
        return None;
    }
    let captured = info
        .type_parameters
        .iter()
        .zip(&arguments)
        .filter(|(_, argument)| argument.kind() == "wildcard");
    Some(captured.map(|((name, _), _)| name.clone()).collect())
}

/// The declared type of the variable `object` names, when it is declared in this file with a wildcard type argument.
fn declared_with_wildcard<'t>(context: &Context<'t>, object: Node<'t>) -> Option<Node<'t>> {
    let name = match object.kind() {
        "identifier" => object,
        "field_access"
            if object
                .child_by_field_name("object")
                .is_some_and(|this| this.kind() == "this") =>
        {
            let Some(field) = object.child_by_field_name("field") else {
                return None;
            };
            field
        }
        _ => return None,
    };
    let text = context.text(name);
    let mut scope = object;
    while let Some(up) = scope.up() {
        scope = up;
        let declarations = named_children(scope).into_iter().chain(match scope.kind() {
            "method_declaration" | "constructor_declaration" | "lambda_expression" => scope
                .child_by_field_name("parameters")
                .map(named_children)
                .unwrap_or_default(),
            _ => Vec::new(),
        });
        for declaration in declarations {
            let holds = match declaration.kind() {
                "field_declaration" | "local_variable_declaration" => crate::java::helpers::declarators(declaration)
                    .into_iter()
                    .any(|declarator| {
                        declarator
                            .child_by_field_name("name")
                            .is_some_and(|named| context.text(named) == text)
                    }),
                "formal_parameter" => declaration
                    .child_by_field_name("name")
                    .is_some_and(|named| context.text(named) == text),
                _ => false,
            };
            if holds {
                let kind = declaration.child_by_field_name("type")?;
                let wildcard = kind.kind() == "generic_type"
                    && named_children(kind)
                        .into_iter()
                        .filter(|part| part.kind() == "type_arguments")
                        .flat_map(named_children)
                        .any(|argument| argument.kind() == "wildcard");
                return wildcard.then_some(kind);
            }
        }
        if object.kind() == "field_access"
            && matches!(
                scope.kind(),
                "class_body" | "enum_body" | "interface_body" | "record_body"
            )
        {
            return None;
        }
    }
    None
}

fn class_variable(kind: &Type, own: &[String]) -> bool {
    match kind {
        Type::Variable(name) => !own.contains(name),
        Type::Class(_, arguments) => arguments.iter().any(|argument| class_variable(argument, own)),
        Type::Array(element) | Type::Bounded(_, element) => class_variable(element, own),
        _ => false,
    }
}

/// Whether the receiver's own type has a wildcard inside each type argument the parameter writes with one.
fn wildcards_where_written(context: &Context, receiver: Node, written: &[Written]) -> bool {
    let Some(Type::Class(_, arguments)) = context.resolver.wildcards().type_of(receiver) else {
        return true;
    };
    arguments.len() != written.len()
        || written
            .iter()
            .zip(&arguments)
            .all(|(how, argument)| *how != Written::ExactWildcard || argument.has_wildcard())
}

/// Splits at commas outside any `<...>`.
fn split_top(text: &str, base: i32) -> Vec<&str> {
    let (mut depth, mut start, mut parts) = (base, 0, Vec::new());
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => depth -= 1,
            b',' if depth == base => {
                parts.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// Whether `receiver` seen as `target` has type arguments contained by those the parameter writes for `target_args`.
fn arguments_fit(context: &Context, receiver: &Type, target: &str, target_args: &[Type], written: &[Written]) -> bool {
    let index = &context.resolver.index;
    let Some(mapped) = index.arguments_as(receiver, target) else {
        return true;
    };
    if mapped.len() != target_args.len() || mapped.len() != written.len() {
        return true;
    }
    mapped.iter().zip(target_args).zip(written).all(|((have, want), how)| {
        let (Type::Class(have, _), Type::Class(want, _)) = (have, want) else {
            return true;
        };
        if want == "java.lang.Object" || want.contains('&') {
            return true;
        }
        match how {
            Written::Exact | Written::ExactWildcard => have == want,
            Written::Extends => index.is_subtype(have, want),
            Written::Super => index.is_subtype(want, have),
            Written::Any => true,
        }
    })
}

fn pretty(context: &Context, node: Node) -> String {
    match node.kind() {
        "scoped_type_identifier" => context.text(node).rsplit('.').next().unwrap_or_default().to_string(),
        "generic_type" => {
            let parts = named_children(node);
            let base = parts.first().map(|base| pretty(context, *base)).unwrap_or_default();
            let given = parts
                .iter()
                .find(|part| part.kind() == "type_arguments")
                .map(|list| named_children(*list))
                .unwrap_or_default();
            let given: Vec<String> = given
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment"))
                .map(|part| pretty(context, part))
                .collect();
            if given.is_empty() {
                base
            } else {
                format!("{base}<{}>", given.join(", "))
            }
        }
        "array_type" => {
            let element = node
                .child_by_field_name("element")
                .map(|element| pretty(context, element))
                .unwrap_or_default();
            let count = node
                .child_by_field_name("dimensions")
                .map_or(1, |dimensions| context.text(dimensions).matches('[').count());
            format!("{element}{}", "[]".repeat(count))
        }
        "wildcard" => {
            let bound = named_children(node)
                .into_iter()
                .filter(|part| !part.kind().ends_with("comment") && !part.kind().ends_with("annotation"))
                .last();
            match bound {
                Some(bound) => {
                    let word = if children(node).iter().any(|part| part.kind() == "super") {
                        "super"
                    } else {
                        "extends"
                    };
                    format!("? {word} {}", pretty(context, bound))
                }
                None => "?".to_string(),
            }
        }
        _ => context.text(node).to_string(),
    }
}

struct Declared<'t> {
    node: Node<'t>,
    key: String,
    private: bool,
    shown: String,
}

fn declared<'t>(context: &Context, member: Node<'t>, owner: &str) -> Option<Declared<'t>> {
    if member.kind() != "method_declaration" {
        return None;
    }
    let name = context.text(member.child_by_field_name("name")?).to_string();
    let list = member.child_by_field_name("parameters");
    let (erased, _, _) = context.resolver.parameters(list);
    let mut key = format!("{name}(");
    if !has_modifier(member, "static") {
        key.push_str(owner);
        key.push(';');
    }
    for kind in &erased {
        key.push_str(&kind.name());
        key.push(';');
    }
    let mut shown = Vec::new();
    for parameter in list.map(children).unwrap_or_default() {
        match parameter.kind() {
            "formal_parameter" => shown.push(pretty(context, parameter.child_by_field_name("type")?)),
            "spread_parameter" => {
                let written = named_children(parameter).into_iter().find(|part| {
                    !part.kind().ends_with("comment")
                        && part.kind() != "modifiers"
                        && part.kind() != "variable_declarator"
                })?;
                shown.push(format!("{}[]", pretty(context, written)));
            }
            _ => {}
        }
    }
    Some(Declared {
        node: member,
        key,
        private: has_modifier(member, "private"),
        shown: format!("{name}({})", shown.join(", ")),
    })
}

pub fn ambiguous_method_reference(context: &Context, node: Node) {
    let body = match node.tag() {
        "class_declaration" | "interface_declaration" | "enum_declaration" | "record_declaration" => {
            node.child_by_field_name("body")
        }
        "class_body"
            if node
                .up()
                .is_some_and(|holder| matches!(holder.kind(), "object_creation_expression" | "enum_constant")) =>
        {
            Some(node)
        }
        _ => None,
    };
    let Some(body) = body else { return };
    let owner = crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, node);
    let Some(owner) = owner else { return };
    let mut methods: Vec<Declared> = Vec::new();
    let mut members = named_children(body);
    if let Some(extra) = members
        .iter()
        .find(|part| part.kind() == "enum_body_declarations")
        .copied()
    {
        members.extend(named_children(extra));
    }
    for member in members {
        if let Some(method) = declared(context, member, &owner) {
            methods.push(method);
        }
    }
    let mut taken: Vec<String> = Vec::new();
    for at in 0..methods.len() {
        let method = &methods[at];
        if taken.contains(&method.key) || context.suppressed("AmbiguousMethodReference", method.node) {
            continue;
        }
        let group: Vec<&Declared> = methods.iter().filter(|other| other.key == method.key).collect();
        if group.len() < 2 {
            continue;
        }
        taken.push(method.key.clone());
        if group.iter().filter(|other| !other.private).count() < 2 {
            continue;
        }
        let clash: Vec<&str> = group
            .iter()
            .filter(|other| other.node != method.node && other.shown != method.shown)
            .map(|other| other.shown.as_str())
            .collect();
        if clash.is_empty() {
            continue;
        }
        let message = format!(
            "This method's reference is ambiguous, its name and functional interface type are the same as: {}",
            clash.join(", ")
        );
        let Some(name) = method.node.child_by_field_name("name") else {
            continue;
        };
        context.report_fixed(
            "AmbiguousMethodReference",
            method.node,
            name.start_byte(),
            &message,
            &[],
        );
    }
}

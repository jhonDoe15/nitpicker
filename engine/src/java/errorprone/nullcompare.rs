//! ImpossibleNullComparison.
use super::Context;
use super::donot::{considered_final, owner_type};
use super::fixes::Fix;
use super::nodes::position;
use super::vars::{Named, named};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::{children, parent};
use crate::java::errorprone::owners::is_descendant;
use crate::java::helpers::arguments;
use crate::java::types::expr::Call;
use crate::java::types::model::Type;
use tree_sitter::Node;

const PROTO: [&str; 2] = [
    "com.google.protobuf.GeneratedMessageLite",
    "com.google.protobuf.GeneratedMessage",
];
const EXTENDABLE: &str = "com.google.protobuf.GeneratedMessage.ExtendableMessage";
const MESSAGE_OR_BUILDER: &str = "com.google.protobuf.MessageOrBuilder";
const EXTENSION_LITE: &str = "com.google.protobuf.ExtensionLite";
const FIELD_DESCRIPTOR: &str = "com.google.protobuf.Descriptors.FieldDescriptor";

#[derive(Clone, Copy)]
enum Fixer<'t> {
    Empty,
    OptionalGet(Node<'t>),
    GuavaOptionalGet(Node<'t>),
    Contains(Node<'t>, &'static str),
    Scalar(Node<'t>),
    Indexed(Node<'t>),
    Vector(Node<'t>),
    Extension(Node<'t>),
}

fn resolved(context: &Context, node: Node<'_>) -> Option<(Call, String)> {
    if node.kind() != "method_invocation" {
        return None;
    }
    let call = context.resolver.resolve_call(node)?;
    let owner = owner_type(node, &call);
    Some((call, owner))
}

fn parameters(call: &Call) -> Vec<String> {
    call.method
        .parameters
        .iter()
        .map(super::super::types::model::Type::name)
        .collect()
}

fn is_proto_call(context: &Context, node: Node) -> bool {
    resolved(context, node)
        .is_some_and(|(call, owner)| !call.method.is_static && is_descendant(context, &owner, &PROTO))
}

fn returns_list(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Class(name, _)) if context.resolver.index.is_subtype(&name, "java.util.List"))
}

fn matches_fixer<'t>(context: &Context, tree: Node<'t>) -> Option<Fixer<'t>> {
    let found = resolved(context, tree);
    if let Some((call, owner)) = &found
        && !call.method.is_static
        && let Some(fixer) = container_fixer(context, tree, call, owner)
    {
        return fixer;
    }
    if matches!(context.resolver.type_of(tree), Some(Type::Primitive(name)) if name != "void") {
        return Some(Fixer::Empty);
    }
    let (call, owner) = found?;
    if call.method.is_static {
        let is_parsed = call.method.name == "valueOf"
            && parameters(&call) == ["java.lang.String"]
            && is_descendant(context, &owner, &["java.lang.Enum", "java.lang.Number"]);
        return is_parsed.then_some(Fixer::Empty);
    }
    if !is_descendant(context, &owner, &PROTO) {
        return None;
    }
    let args = arguments(tree);
    if tree.child_by_field_name("object").is_some() && call.method.name.starts_with("get") {
        match args[..] {
            [] if returns_list(context, tree) => return Some(Fixer::Vector(tree)),
            [] => return Some(Fixer::Scalar(tree)),
            [index] if matches!(context.resolver.type_of(index), Some(Type::Primitive("int"))) => {
                return Some(Fixer::Indexed(tree));
            }
            _ => {}
        }
    }
    reflective_fixer(context, tree, &call, &owner)
}

/// The fix for a value read from a container that has a method to ask whether it is there. `Some(None)` is a call
/// of such a method in a form that has no fix.
fn container_fixer<'t>(context: &Context, tree: Node<'t>, call: &Call, owner: &str) -> Option<Option<Fixer<'t>>> {
    let object = tree.child_by_field_name("object");
    let name = call.method.name.as_str();
    match (owner, name) {
        ("java.util.Optional", "get" | "orElseThrow") => return Some(object.map(Fixer::OptionalGet)),
        ("com.google.common.base.Optional", "get") => return Some(object.map(Fixer::GuavaOptionalGet)),
        _ => {}
    }
    let contains = [
        ("com.google.common.collect.Multimap", "get", "containsKey"),
        ("com.google.common.collect.Table", "row", "containsRow"),
        ("com.google.common.collect.Table", "column", "containsColumn"),
    ];
    let index = context.resolver.index;
    let (.., replacement) = contains
        .into_iter()
        .find(|(class, method, _)| name == *method && index.is_subtype(owner, class))?;
    let object = object.filter(|_| arguments(tree).len() == 1);
    Some(object.map(|object| Fixer::Contains(object, replacement)))
}

/// The fix for a field of a protocol buffer read by its descriptor or extension.
fn reflective_fixer<'t>(context: &Context, tree: Node<'t>, call: &Call, owner: &str) -> Option<Fixer<'t>> {
    let index = context.resolver.index;
    let under = |class: &str| is_descendant(context, owner, &[class]);
    let params = parameters(call);
    let has_no_fix = match call.method.name.as_str() {
        "getRepeatedField" => params == [FIELD_DESCRIPTOR, "int"] && under(MESSAGE_OR_BUILDER),
        "getField" => params == [FIELD_DESCRIPTOR] && under(MESSAGE_OR_BUILDER),
        "getExtension" => params == [EXTENSION_LITE, "int"] && under(EXTENDABLE),
        _ => return None,
    };
    if has_no_fix {
        return Some(Fixer::Empty);
    }
    if call.method.name != "getExtension" || params != [EXTENSION_LITE] || !under(EXTENDABLE) {
        return None;
    }
    let given = context.resolver.type_of(*arguments(tree).first()?)?;
    let is_list = |item: &Type| matches!(item, Type::Class(name, _) if index.is_subtype(name, "java.util.List"));
    Some(match index.arguments_as(&given, EXTENSION_LITE).as_deref() {
        Some([_, item]) if !is_list(item) => Fixer::Extension(tree),
        _ => Fixer::Empty,
    })
}

fn replace_last(text: &str, pattern: &str, replacement: &str) -> String {
    match text.rfind(pattern) {
        Some(at) => format!("{}{}{}", &text[..at], replacement, &text[at + pattern.len()..]),
        None => text.to_string(),
    }
}

fn replacement(context: &Context, fixer: Fixer, negated: bool) -> Option<String> {
    let bang = if negated { "!" } else { "" };
    match fixer {
        Fixer::Empty => None,
        Fixer::OptionalGet(object) => Some(format!(
            "{}{}",
            context.text(object),
            if negated { ".isEmpty()" } else { ".isPresent()" }
        )),
        Fixer::GuavaOptionalGet(object) => Some(format!("{bang}{}.isPresent()", context.text(object))),
        Fixer::Contains(object, method) => {
            let call = parent(object)?;
            Some(format!(
                "{bang}{}.{method}({})",
                context.text(object),
                context.text(*arguments(call).first()?)
            ))
        }
        Fixer::Scalar(call) => {
            let name = context.text(call.child_by_field_name("name")?);
            let has = name.replacen("get", "has", 1);
            let receiver = context.resolver.type_of(call.child_by_field_name("object")?)?;
            if context
                .resolver
                .index
                .methods(&receiver.name(), &has)
                .iter()
                .all(|(_, method)| !method.parameters.is_empty())
            {
                return None;
            }
            let text = replace_last(context.text(call), name, &has);
            Some(if negated { format!("!{text}") } else { text })
        }
        Fixer::Indexed(call) => {
            let name = context.text(call.child_by_field_name("name")?);
            Some(format!(
                "{}.{name}Count() {} {}",
                context.text(call.child_by_field_name("object")?),
                if negated { "<=" } else { ">" },
                context.text(*arguments(call).first()?)
            ))
        }
        Fixer::Vector(call) => {
            let text = format!("{}.isEmpty()", context.text(call));
            Some(if negated { text } else { format!("!{text}") })
        }
        Fixer::Extension(call) => {
            let name = context.text(call.child_by_field_name("name")?);
            let text = replace_last(context.text(call), name, &name.replacen("get", "has", 1));
            Some(if negated { format!("!{text}") } else { text })
        }
    }
}

fn effective<'t>(context: &Context<'t>, tree: Node<'t>) -> Node<'t> {
    if tree.kind() != "identifier" {
        return tree;
    }
    let Some(Named::Variable(declarator)) = named(context, tree) else {
        return tree;
    };
    let Some(value) = declarator.child_by_field_name("value") else {
        return tree;
    };
    if declarator.start_byte() >= tree.start_byte() || !considered_final(context, declarator) {
        return tree;
    }
    let mut inner = value;
    loop {
        match inner.kind() {
            "parenthesized_expression" => match inner.named_child(0) {
                Some(next) => inner = next,
                None => return tree,
            },
            "cast_expression" => match inner.child_by_field_name("value") {
                Some(next) => inner = next,
                None => return tree,
            },
            "method_invocation" if is_proto_call(context, inner) => return inner,
            _ => return tree,
        }
    }
}

fn fixer_of<'t>(context: &Context<'t>, tree: Node<'t>) -> Option<Fixer<'t>> {
    matches_fixer(context, effective(context, tree))
}

fn report(context: &Context, node: Node, at: usize, fix: Fix) {
    if context.suppressed("ProtoFieldNullComparison", node) {
        return;
    }
    let fixes: Vec<Fix> = if fix == Fix::new() { Vec::new() } else { vec![fix] };
    context.report_fixed(
        "ImpossibleNullComparison",
        node,
        at,
        "This value cannot be null, and comparing it to null may be misleading.",
        &fixes,
    );
}

fn comparison(context: &Context, node: Node) {
    let (Some(left), Some(right), Some(operator)) = (
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
        node.child_by_field_name("operator"),
    ) else {
        return;
    };
    let operator = context.text(operator);
    if !matches!(operator, "==" | "!=") {
        return;
    }
    let mut fixer = None;
    if left.kind() == "null_literal" {
        fixer = fixer_of(context, right);
    }
    if right.kind() == "null_literal" {
        fixer = fixer_of(context, left);
    }
    let Some(fixer) = fixer else { return };
    let fix = match replacement(context, fixer, operator == "==") {
        Some(text) => Fix::replace(node.start_byte(), node.end_byte(), text),
        None => Fix::new(),
    };
    report(context, node, position(node), fix);
}

fn is_unit(call: &Call, owner: &str, classes: &[&str], names: &[&str]) -> bool {
    call.method.is_static && classes.contains(&owner) && names.contains(&call.method.name.as_str())
}

fn invocation(context: &Context, node: Node) {
    let name = node.child_by_field_name("name").map(|name| context.text(name));
    if !name.is_some_and(|name| name == "isNotNull" || NULL_CHECKS.iter().any(|(_, known, _)| *known == name)) {
        return;
    }
    let Some((argument, check)) = null_check(context, node) else {
        return;
    };
    let Some(fixer) = fixer_of(context, argument) else {
        return;
    };
    let fix = match check {
        NullCheck::Required => match parent(node) {
            Some(statement) if statement.kind() == "expression_statement" => {
                Some(Fix::new().delete(statement.start_byte(), statement.end_byte()))
            }
            _ => Some(Fix::replace(node.start_byte(), node.end_byte(), context.text(argument))),
        },
        NullCheck::Asserted => replacement(context, fixer, false).map(|text| {
            let start = node.start_byte();
            let end = start + "assertNotNull".len();
            Fix::replace(argument.start_byte(), argument.end_byte(), text).and(start, end, "assertTrue")
        }),
        NullCheck::Optional => node
            .child_by_field_name("name")
            .map(|name| Fix::replace(name.start_byte(), name.end_byte(), "of")),
        NullCheck::Truth => replacement(context, fixer, false)
            .zip(node.child_by_field_name("object"))
            .map(|(text, receiver)| {
                let list = receiver.child_by_field_name("arguments");
                let end = list.map_or(receiver.end_byte(), |list| list.start_byte());
                let select = &context.file.text[receiver.start_byte()..end];
                Fix::replace(node.start_byte(), node.end_byte(), format!("{select}({text}).isTrue()"))
            }),
    };
    report(context, node, position(node), fix.unwrap_or_default());
}

#[derive(Clone, Copy)]
enum NullCheck {
    Required,
    Asserted,
    Optional,
    Truth,
}

const NULL_CHECKS: [(&[&str], &str, NullCheck); 6] = [
    (
        &["com.google.common.base.Preconditions"],
        "checkNotNull",
        NullCheck::Required,
    ),
    (&["com.google.common.base.Verify"], "verifyNotNull", NullCheck::Required),
    (&["java.util.Objects"], "requireNonNull", NullCheck::Required),
    (
        &["junit.framework.Assert", "org.junit.Assert"],
        "assertNotNull",
        NullCheck::Asserted,
    ),
    (&["java.util.Optional"], "ofNullable", NullCheck::Optional),
    (
        &["com.google.common.base.Optional"],
        "fromNullable",
        NullCheck::Optional,
    ),
];

/// The value a call checks for null.
fn null_check<'t>(context: &Context, node: Node<'t>) -> Option<(Node<'t>, NullCheck)> {
    let (call, owner) = resolved(context, node)?;
    let args = arguments(node);
    let is_check = |(classes, name, _): &&(&[&str], &str, NullCheck)| is_unit(&call, &owner, classes, &[*name]);
    if let Some((.., check)) = NULL_CHECKS.iter().find(is_check) {
        let argument = match check {
            NullCheck::Asserted => args.last(),
            NullCheck::Optional if args.len() != 1 => None,
            _ => args.first(),
        };
        return Some((*argument?, *check));
    }
    if call.method.is_static || call.method.name != "isNotNull" {
        return None;
    }
    let receiver = node.child_by_field_name("object")?;
    let (inner, inner_owner) = Some(receiver)
        .filter(|receiver| receiver.kind() == "method_invocation")
        .and_then(|receiver| resolved(context, receiver))?;
    let builder = "com.google.common.truth.StandardSubjectBuilder";
    let is_truth = match inner.method.name.as_str() {
        "assertThat" => inner.method.is_static,
        "that" => !inner.method.is_static && context.resolver.index.is_subtype(&inner_owner, builder),
        _ => false,
    };
    match arguments(receiver)[..] {
        [argument] if is_truth => Some((argument, NullCheck::Truth)),
        _ => None,
    }
}

fn switches(context: &Context, node: Node) {
    let Some(subject) = node.child_by_field_name("condition") else {
        return;
    };
    let mut expression = subject;
    while expression.kind() == "parenthesized_expression" {
        match expression.named_child(0) {
            Some(inner) => expression = inner,
            None => return,
        }
    }
    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    for case in children(body) {
        if !matches!(case.kind(), "switch_rule" | "switch_block_statement_group") {
            continue;
        }
        let Some(label) = children(case).into_iter().find(|part| part.kind() == "switch_label") else {
            continue;
        };
        if !children(label).iter().any(|part| part.kind() == "null_literal") || fixer_of(context, expression).is_none()
        {
            continue;
        }
        report(
            context,
            case,
            case.start_byte(),
            Fix::new().delete(case.start_byte(), case.end_byte()),
        );
    }
}

pub fn impossible_null_comparison(context: &Context, node: Node) {
    match node.tag() {
        "binary_expression" => comparison(context, node),
        "method_invocation" => invocation(context, node),
        "switch_expression" => switches(context, node),
        _ => {}
    }
}

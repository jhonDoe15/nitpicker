//! SI_INSTANCE_BEFORE_FINALS_ASSIGNED (InitializationChain), measured on test code: the static initializer of a class
//! runs `new` on the class itself, and the constructor it calls loads a static field of the class that the static
//! initializer only stores into later, so the constructor sees it empty. A final field or not, but not a constant javac
//! copies in. Only the constructor's own code and the field initializers it runs count, not what it calls (`this(...)`
//! included) and not lambdas. One finding for each class, priority 2, on the line that stores the first such object.
//! The SARIF place is the field the constructor finds empty.
use super::super::attributes::{line_of, loaded, reads};
use super::super::idioms::Compiled;
use super::super::{Context, fields::field_key, names, place};
use super::runs_at;
use crate::engine::source::{ancestor, children};
use crate::java::helpers::has_modifier;
use crate::java::types::model::flag;
use std::collections::HashSet;
use tree_sitter::Node;

pub const PATTERN: &str = "SI_INSTANCE_BEFORE_FINALS_ASSIGNED";

fn static_field(context: &Context, own: &str, node: Node) -> Option<String> {
    let (class, name) = field_key(context, node).filter(|(class, _)| class == own)?;
    let index = context.resolver.index;
    let (_, field) = index.field(&class, &name)?;
    let constant = index.constant_field(&class, &name, &|_| false, true, 0);
    (field.flags & flag::STATIC != 0 && !constant).then_some(name)
}

/// The static field of the class an instruction of its static initializer stores into.
fn stored(context: &Context, own: &str, node: Node) -> Option<String> {
    match node.kind() {
        "assignment_expression" => static_field(context, own, node.child_by_field_name("left")?),
        "variable_declarator" => {
            let field = crate::engine::source::parent(node).filter(|holder| {
                holder.kind() == "constant_declaration"
                    || (holder.kind() == "field_declaration" && has_modifier(*holder, "static"))
            });
            field.and(node.child_by_field_name("value"))?;
            let name = context.text(node.child_by_field_name("name")?);
            let index = context.resolver.index;
            (!index.constant_field(own, name, &|_| false, true, 0)).then(|| name.to_string())
        }
        _ => None,
    }
}

fn loads(context: &Context, own: &str, constructor: &Compiled) -> HashSet<String> {
    let nodes = constructor.nodes.iter();
    nodes
        .filter(|node| matches!(node.kind(), "identifier" | "field_access") && loaded(**node) && reads(**node))
        .filter_map(|node| static_field(context, own, *node))
        .collect()
}

/// The constructor a `new` of the class itself calls.
fn constructor<'m, 'a>(
    context: &Context<'a>,
    own: &str,
    node: Node,
    methods: &'m [Compiled<'a>],
) -> Option<&'m Compiled<'a>> {
    if node.kind() != "object_creation_expression" || children(node).iter().any(|part| part.kind() == "class_body") {
        return None;
    }
    let made = context.resolver.type_node(node.child_by_field_name("type")?)?;
    if made.erased().name() != own {
        return None;
    }
    let (call, _) = context.resolver.call_formals(node)?;
    methods.iter().find(|method| {
        let member = method.member;
        let written = member.child_by_field_name("parameters");
        let parameters = || context.resolver.parameters(written).0;
        match member.kind() {
            "constructor_declaration" => !method.lambda && parameters() == call.method.parameters,
            "class_declaration" | "enum_declaration" => {
                !method.label.contains(".<static initializer for ") && call.method.parameters.is_empty()
            }
            _ => false,
        }
    })
}

pub fn check<'a>(context: &Context<'a>, own: &str, methods: &[Compiled<'a>]) {
    let Some(initializer) = methods
        .iter()
        .find(|method| method.label.contains(".<static initializer for "))
    else {
        return;
    };
    let makes: Vec<(Node<'a>, &Compiled<'a>)> = initializer
        .nodes
        .iter()
        .filter_map(|node| Some((*node, constructor(context, own, *node, methods)?)))
        .collect();
    if makes.is_empty() {
        return;
    }
    let stores: Vec<(Node, String)> = initializer
        .nodes
        .iter()
        .filter_map(|node| Some((*node, stored(context, own, *node)?)))
        .collect();
    let holder = |node: Node<'a>| {
        ancestor(node, &["variable_declarator", "assignment_expression"])
            .filter(|holder| stores.iter().any(|(store, _)| store.id() == holder.id()))
    };
    let early = makes.into_iter().find_map(|(node, constructor)| {
        let read = loads(context, own, constructor);
        let kept = holder(node).map(|holder| holder.id());
        let later = stores
            .iter()
            .find(|(store, name)| runs_at(*store) > runs_at(node) && Some(store.id()) != kept && read.contains(name));
        later.map(|(_, name)| (node, name))
    });
    let Some((node, name)) = early else { return };
    let binary = names::binary(context, own);
    let line = match holder(node) {
        Some(holder) => line_of(context, holder, true),
        None => line_of(context, node, false),
    };
    let place = place::member(context, own, name);
    let message = format!("Static initializer for {binary} creates instance before all static final fields assigned");
    context.report_listed(PATTERN, node, line, message, place, 2, vec![binary]);
}

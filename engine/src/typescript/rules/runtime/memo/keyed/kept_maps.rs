//! Ported from `keyed/kept-maps.mts`: whether only this file adds to a map and nothing removes its entries.
use super::makers::{HandedOut, is_lasting_owner};
use super::owners::removals::removes_only_at_the_end;
use crate::typescript::rules::lifecycles::collections::{
    Binding, Use, collections_of, destructured_from_this, use_kind, uses_of,
};
use crate::typescript::rules::runtime::lifecycles::scopes::is_constructor_function;
use crate::typescript::rules::runtime::memo::clears::is_on_rejection_path;
use crate::typescript::rules::support::nodes::{is_function, name_of, unwrap_expression};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

const READING: [&str; 7] = ["get", "has", "size", "keys", "values", "entries", "forEach"];
static KEPT_FAILURES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)fail|error|reject|negative").expect("pattern"));

/// What holds a map, and the name it has there.
pub struct Place<'v> {
    pub container: Node<'v>,
    pub name: String,
    declared: Option<(SymbolId, Node<'v>)>,
}

pub struct FoundMap {
    pub kept: bool,
    pub handed_out: HandedOut,
}

/// The maps already read, by the index of their container and their name.
pub type KnownMaps = HashMap<(u32, String), FoundMap>;

fn is_new_map(value: Node) -> bool {
    let made = unwrap_expression(value);
    made.is("NewExpression") && name_of(made.node("callee")).as_deref() == Some("Map")
}

pub fn place_of<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> Option<Place<'v>> {
    if receiver.is("Identifier") {
        let variable = scopes.variable_named(receiver)?;
        let definition = scopes
            .defs(variable)
            .into_iter()
            .next()
            .filter(|definition| definition.kind == DefKind::Variable)?;
        let (_, container) = scopes.scope_of(variable)?;
        return Some(Place {
            container,
            name: name_of(Some(receiver))?,
            declared: Some((variable, definition.node)),
        });
    }
    let own = receiver.is("MemberExpression")
        && !receiver.flag("computed")
        && receiver
            .node("object")
            .is_some_and(|object| object.is("ThisExpression"));
    let container = receiver
        .ancestors()
        .find(|ancestor| ancestor.is("ClassBody"))
        .filter(|_| own)?;
    Some(Place {
        container,
        name: name_of(receiver.node("property"))?,
        declared: None,
    })
}

fn binding_at<'v>(scopes: &Scopes<'_, 'v>, place: &Place<'v>) -> Option<Binding<'v>> {
    let name = Some(place.name.clone());
    let Some((variable, node)) = place.declared else {
        return collections_of(scopes, place.container)
            .into_iter()
            .find(|found| found.name == name && found.kind == "Map");
    };
    node.node("init").filter(|init| is_new_map(*init))?;
    Some(Binding {
        name,
        node,
        kind: "Map".to_string(),
        variable: Some(variable),
    })
}

fn is_declaration(used: Node) -> bool {
    used.parent()
        .is_some_and(|parent| parent.is("VariableDeclarator") && parent.node("id") == Some(used))
}

fn is_in_constructor(used: Node) -> bool {
    used.ancestors()
        .find(|ancestor| is_function(*ancestor))
        .is_some_and(is_constructor_function)
}

fn keeps_entries(used: Node, container: Node) -> bool {
    match use_kind(used) {
        Use::Read { method, .. } => method.is_some_and(|method| READING.contains(&method.as_str())),
        Use::Add { method, .. } => method == "set" && !is_on_rejection_path(used),
        Use::Remove => removes_only_at_the_end(used, container),
        Use::Reassign => is_in_constructor(used),
        Use::Escape => is_declaration(used),
    }
}

fn is_private_field(container: Node, name: Option<&str>) -> bool {
    container.nodes("body").into_iter().any(|member| {
        let key = member.node("key");
        member.is("PropertyDefinition")
            && name_of(key).as_deref() == name
            && (key.is_some_and(|key| key.is("PrivateIdentifier"))
                || member.text("accessibility").as_deref() == Some("private"))
    })
}

fn is_read_through_another(container: Node, name: Option<&str>) -> bool {
    container.descendants().into_iter().any(|node| {
        node.is("MemberExpression")
            && !node.node("object").is_some_and(|object| object.is("ThisExpression"))
            && name_of(node.node("property")).as_deref() == name
    })
}

fn is_exported(binding: &Binding) -> bool {
    binding
        .node
        .parent()
        .and_then(|declaration| declaration.parent())
        .is_some_and(|statement| statement.is("ExportNamedDeclaration"))
}

fn is_own(container: Node, binding: &Binding) -> bool {
    let name = binding.name.as_deref();
    if !container.is("ClassBody") {
        return !is_exported(binding);
    }
    is_private_field(container, name)
        && !destructured_from_this(container, name)
        && !is_read_through_another(container, name)
}

fn keeps_failures<'v>(source: &str, scopes: &Scopes<'_, 'v>, place: &Place<'v>) -> bool {
    let Some(binding) = binding_at(scopes, place).filter(|_| !KEPT_FAILURES.is_match(&place.name)) else {
        return false;
    };
    let built_in = scopes.variable_by_name("Map", binding.node.start()).is_none();
    built_in
        && is_own(place.container, &binding)
        && uses_of(scopes, &binding, place.container)
            .into_iter()
            .all(|used| keeps_entries(used, place.container))
        && is_lasting_owner(source, scopes, place.container)
}

pub fn found_map<'v>(source: &str, scopes: &Scopes<'_, 'v>, place: &Place<'v>) -> FoundMap {
    FoundMap {
        kept: keeps_failures(source, scopes, place),
        handed_out: HandedOut::by(place.container),
    }
}

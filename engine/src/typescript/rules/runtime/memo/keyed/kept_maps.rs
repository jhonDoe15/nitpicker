//! Ported from `keyed/kept-maps.mts`: whether only this file adds to a map and nothing removes its entries.
use super::makers::{outlives_its_maker, static_method};
use crate::typescript::rules::lifecycles::close_scopes::{function_name, is_close_name, is_function, name_of, unwrap_expression};
use crate::typescript::rules::lifecycles::collections::{Binding, Use, collections_of, destructured_from_this, use_kind, uses_of};
use crate::typescript::rules::runtime::lifecycles::scopes::is_constructor_function;
use crate::typescript::rules::runtime::memo::clears::is_on_rejection_path;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const READING: [&str; 7] = ["get", "has", "size", "keys", "values", "entries", "forEach"];
static TEST_RESET: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)for_?tests?(?:ing)?$").expect("pattern"));
static KEPT_FAILURES: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)fail|error|reject|negative").expect("pattern"));

struct FoundMap<'v> {
    binding: Binding<'v>,
    container: Node<'v>,
    uses: Vec<Node<'v>>,
}

fn is_new_map(value: Node) -> bool {
    let made = unwrap_expression(value);
    made.is("NewExpression") && name_of(made.node("callee")).as_deref() == Some("Map")
}

fn variable_map<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> Option<FoundMap<'v>> {
    let variable = scopes.variable_named(receiver)?;
    let definition = scopes.defs(variable).into_iter().next().filter(|definition| definition.kind == DefKind::Variable)?;
    definition.node.node("init").filter(|init| is_new_map(*init))?;
    let binding = Binding { name: name_of(Some(receiver)), node: definition.node, kind: "Map".to_string(), variable: Some(variable) };
    let (_, container) = scopes.scope_of(variable)?;
    let uses = uses_of(scopes, &binding, container);
    Some(FoundMap { binding, container, uses })
}

fn field_map<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> Option<FoundMap<'v>> {
    let container = receiver.ancestors().find(|ancestor| ancestor.is("ClassBody"))?;
    let name = name_of(receiver.node("property"));
    let binding = collections_of(scopes, container).into_iter().find(|found| found.name == name && found.kind == "Map")?;
    let uses = uses_of(scopes, &binding, container);
    Some(FoundMap { binding, container, uses })
}

fn map_of<'v>(scopes: &Scopes<'_, 'v>, receiver: Node<'v>) -> Option<FoundMap<'v>> {
    if receiver.is("Identifier") {
        return variable_map(scopes, receiver);
    }
    let own = receiver.is("MemberExpression") && !receiver.flag("computed") && receiver.node("object").is_some_and(|object| object.is("ThisExpression"));
    own.then(|| field_map(scopes, receiver)).flatten()
}

fn is_closing(used: Node) -> bool {
    used.ancestors().filter(|ancestor| is_function(*ancestor)).any(|function| {
        let name = function_name(function);
        is_close_name(name.as_deref()) || name.is_some_and(|name| TEST_RESET.is_match(&name))
    })
}

fn is_declaration(used: Node) -> bool {
    used.parent().is_some_and(|parent| parent.is("VariableDeclarator") && parent.node("id") == Some(used))
}

fn is_in_constructor(used: Node) -> bool {
    used.ancestors().find(|ancestor| is_function(*ancestor)).is_some_and(is_constructor_function)
}

fn keeps_entries(used: Node) -> bool {
    match use_kind(used) {
        Use::Read { method, .. } => method.is_some_and(|method| READING.contains(&method.as_str())),
        Use::Add { method, .. } => method == "set" && !is_on_rejection_path(used),
        Use::Remove => is_closing(used),
        Use::Reassign => is_in_constructor(used),
        Use::Escape => is_declaration(used),
    }
}

fn is_private_field(container: Node, name: Option<&str>) -> bool {
    container.nodes("body").into_iter().any(|member| {
        let key = member.node("key");
        member.is("PropertyDefinition")
            && name_of(key).as_deref() == name
            && (key.is_some_and(|key| key.is("PrivateIdentifier")) || member.text("accessibility").as_deref() == Some("private"))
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
    binding.node.parent().and_then(|declaration| declaration.parent()).is_some_and(|statement| statement.is("ExportNamedDeclaration"))
}

fn is_own(map: &FoundMap) -> bool {
    let name = map.binding.name.as_deref();
    if !map.container.is("ClassBody") {
        return !is_exported(&map.binding);
    }
    is_private_field(map.container, name) && !destructured_from_this(map.container, name) && !is_read_through_another(map.container, name)
}

pub fn is_kept_map<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>) -> bool {
    let Some(map) = static_method(call).and_then(|(_, receiver)| map_of(scopes, unwrap_expression(receiver))) else { return false };
    !map.binding.name.as_deref().is_some_and(|name| KEPT_FAILURES.is_match(name))
        && is_own(&map)
        && map.uses.iter().all(|used| keeps_entries(*used))
        && outlives_its_maker(scopes, call, map.container)
}

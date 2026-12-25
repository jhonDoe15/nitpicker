//! `list-as-map.mts`: a list that is searched by key while it is collected.
use super::super::lookup::is_dedupe;
use super::super::lookup::read_only::is_assignment_target;
use super::super::runs::{eslint_references, method_call_on};
use super::super::scans::fixed::repeats;
use super::super::scans::repetition::is_repeated;
use super::comparison::{Comparison, callback_comparison};
use crate::typescript::rules::repeated_runs::{is_function, member_name, outer_of, some_node, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, text_of};
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const SEARCHES: &[&str] = &["find", "findIndex", "findLast", "findLastIndex", "some"];

struct Collected<'v> {
    symbol: SymbolId,
    boundary: Node<'v>,
}

fn is_empty_array(node: Option<Node>) -> bool {
    node.map(unwrapped)
        .is_some_and(|value| value.is("ArrayExpression") && value.list("elements").is_empty())
}

fn starts_empty(function: Node) -> bool {
    let Some(call) = outer_of(function).parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let callee = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression"));
    callee
        .and_then(member_name)
        .is_some_and(|name| name == "reduce" || name == "reduceRight")
        && is_empty_array(call.list("arguments").get(1).copied().flatten())
}

fn collected_list<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<Collected<'v>> {
    let symbol = variable_of(scopes, identifier)?;
    let definition = first_def(scopes, identifier)?;
    if definition.kind == DefKind::Variable {
        let boundary = is_empty_array(definition.node.node("init"))
            .then(|| definition.node.parent())
            .flatten()?;
        return Some(Collected { symbol, boundary });
    }
    let function = definition.node;
    let first = function
        .has("params")
        .then(|| function.list("params").first().copied().flatten())
        .flatten();
    if definition.kind != DefKind::Parameter
        || !is_function(function)
        || first != Some(definition.name)
        || !starts_empty(function)
    {
        return None;
    }
    Some(Collected {
        symbol,
        boundary: function.parent()?,
    })
}

fn assigned_objects<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Vec<Node<'v>> {
    let Some(symbol) = variable_of(scopes, identifier) else {
        return Vec::new();
    };
    eslint_references(scopes, symbol)
        .into_iter()
        .filter_map(|reference| {
            let used = reference.identifier;
            let assignment = used
                .parent()
                .filter(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(used))?;
            assignment.node("right").filter(|right| right.is("ObjectExpression"))
        })
        .collect()
}

fn objects_of<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Vec<Node<'v>> {
    let value = unwrapped(node);
    if value.is("ObjectExpression") {
        return vec![value];
    }
    let definition = value.is("Identifier").then(|| first_def(scopes, value)).flatten();
    let Some(definition) = definition.filter(|definition| definition.kind == DefKind::Variable) else {
        return Vec::new();
    };
    match definition.node.node("init").filter(|init| init.is("ObjectExpression")) {
        Some(init) => vec![init],
        None => assigned_objects(scopes, value),
    }
}

fn keeps(text: &str, object: Node, key: &str, compared: Node) -> bool {
    let properties = object.nodes("properties");
    let at = properties.iter().position(|property| {
        property.is("Property")
            && property
                .node("key")
                .is_some_and(|name| name.is("Identifier") && name.name().as_deref() == Some(key))
            && property
                .node("value")
                .is_some_and(|value| text_of(text, value) == text_of(text, compared))
    });
    at.is_some_and(|at| {
        !properties[at..].iter().any(|property| {
            property.is("SpreadElement") && property.node("argument").is_none_or(|spread| may_hold(spread, key))
        })
    })
}

fn may_hold(spread: Node, key: &str) -> bool {
    let value = unwrapped(spread);
    let holds = |side: &str| value.node(side).is_none_or(|side| may_hold(side, key));
    match value.kind() {
        "ConditionalExpression" => holds("consequent") || holds("alternate"),
        "LogicalExpression" => holds("right"),
        "ObjectExpression" => value.nodes("properties").into_iter().any(|property| {
            if property.is("SpreadElement") {
                return property.node("argument").is_none_or(|spread| may_hold(spread, key));
            }
            let name = property
                .node("key")
                .filter(|name| name.is("Identifier"))
                .and_then(|name| name.name());
            property.flag("computed") || name.is_none_or(|name| name == key)
        }),
        _ => true,
    }
}

fn carries<'v>(scopes: &Scopes<'_, 'v>, text: &str, added: Node<'v>, comparison: &Comparison<'v>) -> bool {
    let objects = objects_of(scopes, added);
    !objects.is_empty()
        && objects.iter().all(|object| {
            comparison
                .keys
                .iter()
                .zip(&comparison.compared)
                .all(|(key, compared)| keeps(text, *object, key, *compared))
        })
}

#[derive(PartialEq)]
enum Use {
    Adds,
    Keeps,
    Other,
}

fn use_of<'v>(scopes: &Scopes<'_, 'v>, text: &str, node: Node<'v>, comparison: &Comparison<'v>) -> Use {
    if node.parent().is_some_and(|parent| parent.is("ReturnStatement")) {
        return Use::Keeps;
    }
    let Some(method) = method_call_on(node) else {
        return Use::Other;
    };
    if let Some(call) = method.call {
        let added = call.list("arguments").first().copied().flatten();
        if method.name.as_deref() == Some("push") && added.is_some_and(|added| carries(scopes, text, added, comparison))
        {
            return Use::Adds;
        }
        return if method.name.as_deref().is_some_and(|name| SEARCHES.contains(&name)) {
            Use::Keeps
        } else {
            Use::Other
        };
    }
    let Some(member) = method.member else { return Use::Other };
    let assigned = member
        .parent()
        .filter(|parent| parent.is("AssignmentExpression") && parent.node("left") == Some(member));
    if let Some(item) = assigned.and_then(|assignment| assignment.node("right")) {
        return if carries(scopes, text, item, comparison) {
            Use::Keeps
        } else {
            Use::Other
        };
    }
    if is_assignment_target(member) {
        Use::Other
    } else {
        Use::Keeps
    }
}

fn is_collected_by_key<'v>(
    scopes: &Scopes<'_, 'v>,
    text: &str,
    collected: &Collected<'v>,
    call: Node<'v>,
    comparison: &Comparison<'v>,
) -> bool {
    let repeating = call
        .ancestors()
        .filter(|node| repeats(*node) && !node.contains(collected.boundary))
        .last();
    let Some(repeating) = repeating else { return false };
    let names: Vec<Node> = scopes
        .defs(collected.symbol)
        .iter()
        .map(|definition| definition.name)
        .collect();
    let uses: Vec<Use> = eslint_references(scopes, collected.symbol)
        .iter()
        .filter(|reference| !names.contains(&reference.identifier) && repeating.contains(reference.identifier))
        .map(|reference| use_of(scopes, text, reference.identifier, comparison))
        .collect();
    uses.contains(&Use::Adds) && !uses.contains(&Use::Other)
}

fn key_changes(call: Node, keys: &[String]) -> bool {
    let owner = call
        .ancestors()
        .find(|node| is_function(*node))
        .or_else(|| call.ancestors().last());
    owner.is_some_and(|owner| {
        some_node(owner, &mut |node| {
            member_name(node).is_some_and(|name| keys.contains(&name)) && is_assignment_target(node)
        })
    })
}

/// The list's name and the key, when a search by key only finds what the same loop collected.
pub fn list_as_map<'v>(module: &Module<'_, '_, 'v>, text: &str, call: Node<'v>) -> Option<(String, String)> {
    let callee = unwrapped(call.node("callee")?);
    let arguments = call.list("arguments");
    let [Some(callback)] = arguments.as_slice() else {
        return None;
    };
    if !callee.is("MemberExpression") || !member_name(callee).is_some_and(|name| SEARCHES.contains(&name.as_str())) {
        return None;
    }
    let receiver = unwrapped(callee.node("object")?);
    let comparison = callback_comparison(*callback)?;
    let collected = receiver
        .is("Identifier")
        .then(|| collected_list(module, receiver))
        .flatten()?;
    if !is_repeated(module, call, collected.boundary)
        || is_dedupe(module, text, call, receiver, &comparison.compared)
        || !is_collected_by_key(module, text, &collected, call, &comparison)
        || key_changes(call, &comparison.keys)
    {
        return None;
    }
    Some((receiver.name()?.into_owned(), comparison.keys.join(" and ")))
}

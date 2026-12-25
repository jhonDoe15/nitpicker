//! `kept-short.mts`: why a copy made on every pass does not grow without bound.
use crate::typescript::rules::repeated_runs::{member_name, some_node, unwrapped};
use crate::typescript::rules::repeated_work::{first_def, reads_name, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::lookup::read_only::is_assignment_target;
use crate::typescript::rules::value_collections::costly_forms::runs::number_value;
use crate::typescript::rules::value_collections::costly_forms::scans::fixed::reads_element;
use std::borrow::Cow;

const CUTTING: &[&str] = &["clear", "delete", "pop", "shift", "splice"];
const KEEPING: &[&str] = &["add", "push", "set", "unshift"];
const FEW_BYTES: f64 = 4096.0;

fn written(text: &str, node: Node, target: &str) -> bool {
    let found = text_of(text, node);
    found == target || target.strip_prefix(found).is_some_and(|rest| rest.starts_with('.'))
}

/// Whether something in the region, other than the copy itself, writes the target.
pub fn rewrites<'v>(text: &str, region: Node<'v>, site: Node<'v>, holds: &dyn Fn(Node<'v>) -> bool) -> bool {
    let Some(left) = site.node("left") else { return false };
    let target = text_of(text, left);
    region.view.nodes().filter(|node| region.contains(*node)).any(|node| {
        node != left
            && node.parent() != Some(site)
            && (node.is("Identifier") || node.is("MemberExpression"))
            && is_assignment_target(node)
            && written(text, node, target)
            && holds(node)
    })
}

fn called(node: Node<'_>) -> Option<(Node<'_>, String)> {
    let callee = node
        .is("CallExpression")
        .then(|| node.node("callee"))
        .flatten()
        .filter(|callee| callee.is("MemberExpression"))?;
    Some((callee.node("object")?, member_name(callee)?))
}

fn cuts(text: &str, node: Node, target: &str) -> bool {
    if node.is("MemberExpression") {
        return member_name(node).as_deref() == Some("length")
            && is_assignment_target(node)
            && node
                .node("object")
                .is_some_and(|object| text_of(text, object) == target);
    }
    called(node).is_some_and(|(object, method)| CUTTING.contains(&method.as_str()) && text_of(text, object) == target)
}

fn keeps_copy(text: &str, node: Node, target: &str) -> bool {
    called(node).is_some_and(|(object, method)| {
        KEEPING.contains(&method.as_str())
            && text_of(text, object) != target
            && node
                .nodes("arguments")
                .into_iter()
                .any(|argument| text_of(text, argument) == target)
    })
}

pub fn keeps_snapshots(text: &str, region: Node, target: &str) -> bool {
    some_node(region, &mut |node| keeps_copy(text, node, target))
}

fn own_method_writes<'v>(text: &str, node: Node<'v>, site: Node<'v>) -> bool {
    let Some((object, name)) = called(node) else {
        return false;
    };
    let own_target = site
        .node("left")
        .is_some_and(|left| text_of(text, left).starts_with("this."));
    if !object.is("ThisExpression") || !own_target {
        return false;
    }
    let Some(body) = node.ancestors().find(|ancestor| ancestor.is("ClassBody")) else {
        return false;
    };
    body.nodes("body").into_iter().any(|element| {
        element.is("MethodDefinition")
            && element
                .node("key")
                .is_some_and(|key| key.is("Identifier") && key.name().as_deref() == Some(name.as_str()))
            && rewrites(text, element, site, &|_| true)
    })
}

pub fn stays_short<'v>(text: &str, region: Node<'v>, site: Node<'v>) -> bool {
    let Some(target) = site.node("left").map(|left| text_of(text, left)) else {
        return false;
    };
    some_node(region, &mut |node| {
        cuts(text, node, target) || keeps_copy(text, node, target) || own_method_writes(text, node, site)
    })
}

pub fn reads_until_enough(text: &str, region: Node, site: Node) -> bool {
    let Some(target) = site.node("left").map(|left| text_of(text, left)) else {
        return false;
    };
    let length = format!("{target}.length");
    some_node(region, &mut |node| {
        if !node.is("BinaryExpression") || !matches!(node.text("operator").as_deref(), Some("<" | "<=" | ">" | ">=")) {
            return false;
        }
        let (Some(left), Some(right)) = (node.node("left").map(unwrapped), node.node("right").map(unwrapped)) else {
            return false;
        };
        let other = if text_of(text, left) == length {
            right
        } else if text_of(text, right) == length {
            left
        } else {
            return false;
        };
        number_value(Some(other)).map_or_else(
            || text_of(text, other).contains(target),
            |number| number > 0.0 && number <= FEW_BYTES,
        )
    })
}

/// A `Buffer` that the file declares or imports from somewhere other than Node.
pub fn is_foreign_buffer<'v>(scopes: &Scopes<'_, 'v>, name: Node<'v>) -> bool {
    let Some(definition) = first_def(scopes, name) else {
        return false;
    };
    let import = definition.node.parent().filter(|parent| parent.is("ImportDeclaration"));
    let source = import
        .and_then(|import| import.node("source"))
        .and_then(|source| source.text("value").map(Cow::into_owned));
    !matches!(source.as_deref(), Some("buffer" | "node:buffer"))
}

fn loop_names(region: Node) -> Vec<String> {
    let mut bound = if region.has("params") {
        region.nodes("params")
    } else {
        Default::default()
    };
    if region.is("ForOfStatement") || region.is("ForInStatement") {
        bound.extend(region.node("left"));
    }
    let mut names = Vec::new();
    for node in bound {
        some_node(node, &mut |child| {
            if let Some(name) = child.name().filter(|_| child.is("Identifier")) {
                names.push(name.into_owned());
            }
            false
        });
    }
    names
}

fn computed_keys(value: Node) -> Vec<Node> {
    let properties = value.nodes("properties");
    properties
        .into_iter()
        .filter(|property| property.is("Property") && property.flag("computed"))
        .filter_map(|property| property.node("key"))
        .collect()
}

fn keyed_by_element<'v>(scopes: &Scopes<'_, 'v>, value: Node<'v>, site: Node<'v>) -> bool {
    computed_keys(value).into_iter().any(|key| {
        std::iter::once(site)
            .chain(site.ancestors())
            .any(|node| reads_element(scopes, key, node))
    })
}

fn for_one_key<'v>(scopes: &Scopes<'_, 'v>, region: Node<'v>, site: Node<'v>) -> bool {
    let value = site.node("right").filter(|value| value.is("ObjectExpression"));
    if value.is_none_or(|value| keyed_by_element(scopes, value, site)) {
        return false;
    }
    let names = loop_names(region);
    let mut child = site;
    for node in site.ancestors() {
        if node.is("IfStatement") && node.node("consequent") == Some(child) {
            let test = node.node("test").map(unwrapped).filter(|test| {
                test.is("BinaryExpression")
                    && test.text("operator").as_deref() == Some("===")
                    && test
                        .node("right")
                        .is_some_and(|right| right.is("Literal") && right.text("value").is_some())
            });
            let held = test.and_then(|test| test.node("left"));
            if held.is_some_and(|held| names.iter().any(|name| reads_name(held, name))) {
                return true;
            }
        }
        child = node;
    }
    false
}

fn same_every_pass<'v>(scopes: &Scopes<'_, 'v>, site: Node<'v>) -> bool {
    let Some(value) = site
        .node("right")
        .map(unwrapped)
        .filter(|value| value.is("ObjectExpression"))
    else {
        return false;
    };
    let spreads = value
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("SpreadElement"))
        .count();
    !computed_keys(value).is_empty() && spreads == 1 && !keyed_by_element(scopes, value, site)
}

pub fn adds_nothing_new<'v>(scopes: &Scopes<'_, 'v>, region: Node<'v>, site: Node<'v>) -> bool {
    for_one_key(scopes, region, site) || same_every_pass(scopes, site)
}

/// Whether what a helper or a named reducer returns has an entry the source did not.
pub fn adds_entry<'v>(scopes: &Scopes<'_, 'v>, text: &str, container: Node<'v>) -> bool {
    if container.is("ArrayExpression") {
        return container.list("elements").len() > 1;
    }
    if !container.is("ObjectExpression") {
        return false;
    }
    let properties = container.nodes("properties");
    let spread = properties.iter().find(|property| property.is("SpreadElement"));
    let base = spread
        .and_then(|spread| spread.node("argument"))
        .map_or_default(|argument| text_of(text, argument));
    properties.into_iter().any(|property| {
        if !property.is("Property") || !property.flag("computed") {
            return false;
        }
        let (Some(key), Some(value)) = (property.node("key"), property.node("value")) else {
            return false;
        };
        let read = format!("{base}[{}]", text_of(text, key));
        !some_node(value, &mut |node| replaces(scopes, text, node, &read))
    })
}

fn replaces<'v>(scopes: &Scopes<'_, 'v>, text: &str, node: Node<'v>, read: &str) -> bool {
    let falls_back = node.parent().is_some_and(|parent| {
        parent.is("LogicalExpression")
            && parent.text("operator").as_deref() != Some("&&")
            && parent.node("left") == Some(node)
    });
    if falls_back {
        return false;
    }
    if text_of(text, node) == read {
        return true;
    }
    let definition = node.is("Identifier").then(|| first_def(scopes, node)).flatten();
    let held = definition.filter(|definition| {
        definition
            .node
            .parent()
            .is_some_and(|parent| parent.text("kind").as_deref() == Some("const"))
    });
    held.and_then(|definition| definition.node.node("init"))
        .is_some_and(|init| text_of(text, init) == read)
}

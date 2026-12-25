//! The inline `style` object test: which object literals a `style` attribute can hold, and whether one is made of
//! fixed values.
use crate::typescript::rules::escaping::is_valid_regex;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::js_number;
use std::collections::HashSet;

/// How many lookups one `style` value gets, so that an initializer that reads itself ends (`const w = { a: w.a.a }`).
const MAX_LOOKUPS: usize = 1000;

struct Lookup<'v> {
    expression: Node<'v>,
    keys: Vec<String>,
}

/// `String(value)` of a literal.
pub fn literal_text(literal: Node) -> String {
    match literal.get("value") {
        Value::Text(..) => literal.text("value").map(|text| text.into_owned()).unwrap_or_default(),
        Value::Number(number) => js_number(number),
        Value::Bool(flag) => flag.to_string(),
        _ if literal.get("bigint") != Value::Null => {
            literal.text("bigint").map(|text| text.into_owned()).unwrap_or_default()
        }
        _ if literal.get("regex") != Value::Null => regex_text(literal),
        _ => "null".to_string(),
    }
}

/// `String(regex)`: `/source/flags` with the flags in the order JavaScript prints them, or `null` when the literal
/// cannot be built.
fn regex_text(literal: Node) -> String {
    let Value::Node(at) = literal.get("regex") else {
        return "null".to_string();
    };
    let regex = literal.view.at(at);
    let pattern = regex.text("pattern").unwrap_or_default();
    let flags = regex.text("flags").unwrap_or_default();
    if !is_valid_regex(&pattern, &flags) {
        return "null".to_string();
    }
    let sorted: String = "dgimsuvy".chars().filter(|flag| flags.contains(*flag)).collect();
    format!("/{pattern}/{sorted}")
}

/// `staticKey`.
fn static_key(node: Node, computed: bool) -> Option<String> {
    if node.is("Literal") {
        return Some(literal_text(node));
    }
    (node.is("Identifier") && !computed)
        .then(|| node.name().map(|name| name.into_owned()))
        .flatten()
}

fn is_custom_property(property: Node) -> bool {
    property.is("Property")
        && property.node("key").is_some_and(|key| {
            key.is("Literal")
                && matches!(key.get("value"), Value::Text(..))
                && key.text("value").is_some_and(|text| text.starts_with("--"))
        })
}

/// `initializersOf`: the initializer of a variable declared once as `const x = ...` or `let x = ...`.
fn initializers_of<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Vec<Node<'s>> {
    let Some(variable) = variable_of(scopes, identifier) else {
        return Vec::new();
    };
    let definitions = scopes.defs(variable);
    let [definition] = definitions.as_slice() else {
        return Vec::new();
    };
    let declarator = definition.node;
    let plain = definition.kind == DefKind::Variable
        && declarator.is("VariableDeclarator")
        && declarator.node("id").is_some_and(|id| id.is("Identifier"));
    declarator.node("init").filter(|_| plain).into_iter().collect()
}

fn property_values<'v>(object: Node<'v>, key: Option<&String>) -> Vec<Node<'v>> {
    object
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property"))
        .filter(|property| {
            property
                .node("key")
                .and_then(|name| static_key(name, property.flag("computed")))
                .as_ref()
                == key
        })
        .filter_map(|property| property.node("value"))
        .collect()
}

fn inner_expressions<'s>(scopes: &Scopes<'_, 's>, expression: Node<'s>) -> Vec<Node<'s>> {
    match expression.kind() {
        "TSSatisfiesExpression" | "TSAsExpression" | "TSNonNullExpression" => {
            expression.node("expression").into_iter().collect()
        }
        "ConditionalExpression" => [expression.node("consequent"), expression.node("alternate")]
            .into_iter()
            .flatten()
            .collect(),
        "LogicalExpression" => [expression.node("left"), expression.node("right")]
            .into_iter()
            .flatten()
            .collect(),
        "Identifier" => initializers_of(scopes, expression),
        _ => Vec::new(),
    }
}

fn next_lookups<'s>(scopes: &Scopes<'_, 's>, lookup: &Lookup<'s>) -> Vec<Lookup<'s>> {
    let expression = lookup.expression;
    if expression.is("ObjectExpression") {
        let rest = lookup.keys[..lookup.keys.len().saturating_sub(1)].to_vec();
        return property_values(expression, lookup.keys.last())
            .into_iter()
            .map(|value| Lookup {
                expression: value,
                keys: rest.clone(),
            })
            .collect();
    }
    if expression.is("MemberExpression") {
        let key = expression
            .node("property")
            .and_then(|property| static_key(property, expression.flag("computed")));
        let (Some(key), Some(object)) = (key, expression.node("object")) else {
            return Vec::new();
        };
        let mut keys = lookup.keys.clone();
        keys.push(key);
        return vec![Lookup {
            expression: object,
            keys,
        }];
    }
    inner_expressions(scopes, expression)
        .into_iter()
        .map(|inner| Lookup {
            expression: inner,
            keys: lookup.keys.clone(),
        })
        .collect()
}

/// `objectLiteralsIn`.
fn object_literals_in<'s>(scopes: &Scopes<'_, 's>, start: Node<'s>) -> Vec<Node<'s>> {
    let mut pending = vec![Lookup {
        expression: start,
        keys: Vec::new(),
    }];
    let mut seen: HashSet<(u32, String)> = HashSet::new();
    let mut objects = Vec::new();
    let mut at = 0;
    while at < pending.len().min(MAX_LOOKUPS) {
        let lookup = std::mem::replace(
            &mut pending[at],
            Lookup {
                expression: start,
                keys: Vec::new(),
            },
        );
        at += 1;
        if !seen.insert((lookup.expression.index, lookup.keys.join("."))) {
            continue;
        }
        if lookup.expression.is("ObjectExpression") && lookup.keys.is_empty() {
            objects.push(lookup.expression);
        } else {
            let next = next_lookups(scopes, &lookup);
            pending.extend(next);
        }
    }
    objects
}

/// `staticChildren`: the nodes to check next, `None` when the node is not a fixed value.
fn static_children(node: Node) -> Option<Vec<Node>> {
    match node.kind() {
        "Literal" => Some(Vec::new()),
        "TemplateLiteral" => node.nodes("expressions").is_empty().then(Vec::new),
        "UnaryExpression" => node
            .node("argument")
            .is_some_and(|argument| argument.is("Literal"))
            .then(Vec::new),
        "ArrayExpression" => node.list("elements").into_iter().collect(),
        "ObjectExpression" => node
            .nodes("properties")
            .into_iter()
            .map(|property| {
                Some(property)
                    .filter(|property| property.is("Property") && !property.flag("computed"))
                    .and_then(|property| property.node("value"))
            })
            .collect(),
        _ => None,
    }
}

fn is_static_value(root: Node) -> bool {
    let mut pending = vec![root];
    let mut at = 0;
    while at < pending.len() {
        let Some(next) = static_children(pending[at]) else {
            return false;
        };
        pending.extend(next);
        at += 1;
    }
    true
}

/// `isInlineStyleObject` past the attribute's name: a `style={...}` that holds an object of fixed values.
pub fn is_inline_style_object(scopes: &Scopes, attribute: Node) -> bool {
    let Some(value) = attribute
        .node("value")
        .filter(|value| value.is("JSXExpressionContainer"))
    else {
        return false;
    };
    let Some(expression) = value.node("expression") else {
        return false;
    };
    object_literals_in(scopes, expression)
        .into_iter()
        .any(|object| !object.nodes("properties").into_iter().all(is_custom_property) && is_static_value(object))
}

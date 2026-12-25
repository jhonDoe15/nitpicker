//! The plugin's own value helpers over `getStaticValue`: owned variables, `+` chains, `.source` of a regular
//! expression and the template and variable forms it reads before falling back to eslint-utils.
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::static_value::calls::joined;
use crate::typescript::rules::support::static_value::coerce::{number_of, primitive, string_of};
use crate::typescript::rules::support::static_value::{Js, static_value};
use crate::typescript::rules::support::view::{Node, Value};
use std::collections::HashSet;

/// `findSimpleVariable`: the one `{var,let,const} name = ...` definition of what `identifier` names.
fn simple_definition<'v>(scopes: &Scopes<'_, 'v>, identifier: Node<'v>) -> Option<(oxc_semantic::SymbolId, Def<'v>)> {
    let symbol = scopes.declared_named(identifier)?;
    let mut definitions = scopes.defs(symbol);
    if definitions.len() != 1 {
        return None;
    }
    let definition = definitions.pop()?;
    let simple =
        definition.kind == DefKind::Variable && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    simple.then_some((symbol, definition))
}

/// `dereferenceOwnedVariable`: the initializer of a variable that only this expression reads, followed through.
pub fn dereference_owned<'v>(scopes: &Scopes<'_, 'v>, expression: Node<'v>) -> Node<'v> {
    if !expression.is("Identifier") {
        return expression;
    }
    let Some((symbol, definition)) = simple_definition(scopes, expression) else {
        return expression;
    };
    let exported = definition
        .node
        .parent()
        .and_then(|declaration| declaration.parent())
        .is_some_and(|holder| holder.is("ExportNamedDeclaration"));
    let references = scopes.references_with_types(symbol);
    let Some(init) = definition.node.node("init") else {
        return expression;
    };
    let owned = match references.as_slice() {
        [first, second] => first.write && first.identifier == definition.name && second.identifier == expression,
        _ => false,
    };
    if exported || !owned {
        return expression;
    }
    dereference_owned(scopes, init)
}

/// `dereferenceVariable`: the initializer of a constant, or of a variable written once and only read after.
pub fn dereference<'v>(scopes: &Scopes<'_, 'v>, expression: Node<'v>) -> Node<'v> {
    let mut at = expression;
    let mut passed = HashSet::new();
    while at.is("Identifier") {
        let Some((symbol, definition)) = simple_definition(scopes, at) else {
            break;
        };
        let Some(init) = definition.node.node("init") else {
            break;
        };
        if !passed.insert(symbol) {
            return expression;
        }
        if definition
            .node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            != Some("const")
        {
            let references = scopes.references_with_types(symbol);
            let inits = references
                .iter()
                .filter(|reference| reference.write && reference.identifier == definition.name)
                .count();
            let reads = references
                .iter()
                .filter(|reference| reference.read && !reference.write)
                .count();
            if inits != 1 || reads + inits != references.len() {
                break;
            }
        }
        at = init;
    }
    at
}

/// `flattenPlus`: the operands of a chain of `+`, owned variables followed.
pub fn flatten_plus<'v>(scopes: &Scopes<'_, 'v>, expression: Node<'v>) -> Vec<Node<'v>> {
    if expression.is("BinaryExpression") && expression.text("operator").as_deref() == Some("+") {
        let (Some(left), Some(right)) = (expression.node("left"), expression.node("right")) else {
            return vec![expression];
        };
        let mut found = if left.is("PrivateIdentifier") {
            vec![left]
        } else {
            flatten_plus(scopes, left)
        };
        found.extend(flatten_plus(scopes, right));
        return found;
    }
    let followed = dereference_owned(scopes, expression);
    if followed != expression {
        flatten_plus(scopes, followed)
    } else {
        vec![expression]
    }
}

/// `getPropertyName` of the plugin: a static name, or with `scopes` a computed key's constant string.
pub fn property_name(scopes: Option<&Scopes>, member: Node) -> Option<String> {
    let property = member.node("property")?;
    if property.is("PrivateIdentifier") {
        return None;
    }
    if !member.flag("computed") {
        return property.name().map(|name| name.into_owned());
    }
    match scopes {
        Some(scopes) => string_if_constant(scopes, property),
        None => string_literal(property),
    }
}

pub fn string_literal(node: Node) -> Option<String> {
    (node.is("Literal") && matches!(node.get("value"), Value::Text(..)))
        .then(|| node.text("value").map(|text| text.into_owned()))
        .flatten()
}

pub fn is_regex_literal(node: Node) -> bool {
    node.is("Literal") && matches!(node.get("regex"), Value::Node(_))
}

/// `getStringIfConstant` of the plugin.
pub fn string_if_constant(scopes: &Scopes, node: Node) -> Option<String> {
    if matches!(
        node.kind(),
        "BinaryExpression" | "MemberExpression" | "Identifier" | "TemplateLiteral"
    ) {
        return string_of(&plugin_static(scopes, node)?);
    }
    if node.is("Literal") && node.get("value") == Value::Null {
        if let Some(regex) = node.node("regex").or_else(|| match node.get("regex") {
            Value::Node(at) => Some(node.view.at(at)),
            _ => None,
        }) {
            return Some(format!("/{}/{}", regex.text("pattern")?, regex.text("flags")?));
        }
        if let Some(digits) = node.text("bigint") {
            return Some(digits.into_owned());
        }
    }
    string_of(&static_value(scopes, node)?)
}

/// The source text of a regular expression value, `/pattern/flags`.
pub fn regex_parts(raw: &str) -> Option<(&str, &str)> {
    let last = raw.rfind('/')?;
    Some((raw.get(1..last)?, &raw[last + 1..]))
}

/// `getStaticValue` of the plugin.
pub fn plugin_static(scopes: &Scopes, node: Node) -> Option<Js> {
    match node.kind() {
        "BinaryExpression" if node.text("operator").as_deref() == Some("+") => {
            let left = plugin_static(scopes, node.node("left")?)?;
            let right = plugin_static(scopes, node.node("right")?)?;
            let (left, right) = (primitive(&left)?, primitive(&right)?);
            if matches!(left, Js::Str(_)) || matches!(right, Js::Str(_)) {
                return Some(Js::Str(joined(string_of(&left)?, &string_of(&right)?)?));
            }
            Some(Js::Num(number_of(&left)? + number_of(&right)?))
        }
        "MemberExpression" if property_name(Some(scopes), node).as_deref() == Some("source") => {
            match plugin_static(scopes, node.node("object")?) {
                Some(Js::Regex(raw)) => Some(Js::Str(regex_parts(&raw)?.0.to_string())),
                _ => static_value(scopes, node),
            }
        }
        "TemplateLiteral" => {
            let mut values = Vec::new();
            for expression in node.nodes("expressions") {
                values.push(plugin_static(scopes, expression)?);
            }
            let quasis = node.nodes("quasis");
            let cooked = |index: usize| match quasis.get(index).map(|quasi| quasi.get("value")) {
                Some(Value::Node(at)) => node.view.at(at).text("cooked").map(|text| text.into_owned()),
                _ => None,
            };
            let mut text = cooked(0).unwrap_or_else(|| "null".to_string());
            for (index, value) in values.iter().enumerate() {
                text = joined(text, &string_of(value)?)?;
                text = joined(text, &cooked(index + 1).unwrap_or_else(|| "null".to_string()))?;
            }
            Some(Js::Str(text))
        }
        "Identifier" => {
            let followed = dereference(scopes, node);
            match scopes.variable_named(node).filter(|_| followed != node) {
                Some(symbol) => scopes
                    .followed
                    .value(symbol, symbol, || plugin_static(scopes, followed)),
                None => static_value(scopes, node),
            }
        }
        _ => static_value(scopes, node),
    }
}

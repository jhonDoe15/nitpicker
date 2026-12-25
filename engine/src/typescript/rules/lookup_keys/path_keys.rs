//! `path-keys.mts`: a key that adds one step to the path kept in a property (`` `${owner.key}.${field}` `` kept as
//! `key` again) in a collection whose keys the file splits on the same delimiter.
use crate::typescript::rules::security_values::{defs, is_text, resolve_constant, variable_of};
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

const EXTENSION_TEXTS: usize = 3;

struct Extension {
    delimiter: String,
    property: String,
}

fn plain_member(node: Option<Node>) -> Option<Node> {
    node.filter(|node| node.is("MemberExpression") && !node.flag("computed"))
}

fn cooked(quasi: Node) -> Option<String> {
    let Value::Node(value) = quasi.get("value") else {
        return None;
    };
    quasi.view.at(value).text("cooked").map(|text| text.into_owned())
}

fn text_of_part(part: Node) -> Option<Node> {
    let converted = part.is("CallExpression") && name_of(part.node("callee")).as_deref() == Some("String");
    if converted {
        part.list("arguments").first().copied().flatten()
    } else {
        Some(part)
    }
}

fn extension_of(value: Node) -> Option<Extension> {
    let texts: Vec<Option<String>> = value.nodes("quasis").into_iter().map(cooked).collect();
    if !value.is("TemplateLiteral")
        || texts.len() != EXTENSION_TEXTS
        || texts[0].as_deref() != Some("")
        || texts[2].as_deref() != Some("")
    {
        return None;
    }
    let extended = value.nodes("expressions").first().copied().and_then(text_of_part);
    Some(Extension {
        delimiter: texts[1].clone()?,
        property: name_of(plain_member(extended)?.node("property"))?,
    })
}

fn is_kept_as(scopes: &Scopes, key: Node, property: &str) -> bool {
    let Some(variable) = variable_of(scopes, key).filter(|_| key.is("Identifier")) else {
        return false;
    };
    scopes.references(variable).into_iter().any(|reference| {
        reference.identifier.parent().is_some_and(|kept| {
            kept.is("Property")
                && kept.parent().is_some_and(|object| object.is("ObjectExpression"))
                && !kept.flag("computed")
                && kept
                    .node("value")
                    .is_some_and(|value| value.start() == reference.identifier.start())
                && name_of(kept.node("key")).as_deref() == Some(property)
        })
    })
}

fn declared_name_of(binding: Option<Node>) -> Option<Node> {
    match binding {
        Some(pattern) if pattern.is("ArrayPattern") => pattern.list("elements").first().copied().flatten(),
        _ => binding,
    }
}

fn iterated_by<'s>(definition: &Def<'s>) -> Option<Node<'s>> {
    if definition.kind == DefKind::Variable {
        let declaration = definition.node.parent()?;
        let lp = declaration
            .parent()
            .filter(|lp| lp.is("ForOfStatement") && lp.node("left") == Some(declaration))?;
        return lp
            .node("right")
            .filter(|_| declared_name_of(definition.node.node("id")) == Some(definition.name));
    }
    let callback = definition.node;
    if definition.kind != DefKind::Parameter
        || declared_name_of(callback.list("params").first().copied().flatten()) != Some(definition.name)
    {
        return None;
    }
    let call = callback.parent().filter(|call| {
        call.is("CallExpression") && call.list("arguments").first().copied().flatten() == Some(callback)
    })?;
    plain_member(call.node("callee"))?
        .node("object")
        .filter(|receiver| !receiver.is("Identifier"))
}

fn iterated_collection(iterated: Node) -> Option<Node> {
    let elements = iterated.list("elements");
    let spread = elements
        .first()
        .copied()
        .flatten()
        .filter(|element| iterated.is("ArrayExpression") && elements.len() == 1 && element.is("SpreadElement"));
    let source = spread.map_or(Some(iterated), |spread| spread.node("argument"))?;
    let view = plain_member(source.node("callee").filter(|_| source.is("CallExpression")));
    match view.filter(|view| matches!(name_of(view.node("property")).as_deref(), Some("entries" | "keys"))) {
        Some(view) => view.node("object"),
        None => Some(source),
    }
}

fn bound_function_name(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    function
        .parent()
        .filter(|parent| parent.is("VariableDeclarator"))?
        .node("id")
        .filter(|id| id.is("Identifier"))
}

/// The variable itself and, for a parameter of a function of this file, the variables its calls give for it.
fn given_variables<'s>(scopes: &Scopes<'_, 's>, variable: SymbolId) -> Vec<SymbolId> {
    let mut given = vec![variable];
    let Some(definition) = scopes
        .defs(variable)
        .into_iter()
        .next()
        .filter(|definition| definition.kind == DefKind::Parameter)
    else {
        return given;
    };
    let Some(index) = definition
        .node
        .list("params")
        .into_iter()
        .position(|parameter| parameter == Some(definition.name))
    else {
        return given;
    };
    let Some(function) = bound_function_name(definition.node).and_then(|name| variable_of(scopes, name)) else {
        return given;
    };
    for reference in scopes.references(function) {
        let call = reference
            .identifier
            .parent()
            .filter(|call| call.is("CallExpression") && call.node("callee") == Some(reference.identifier));
        let argument = call
            .and_then(|call| call.list("arguments").get(index).copied().flatten())
            .filter(|argument| argument.is("Identifier"));
        given.extend(argument.and_then(|argument| variable_of(scopes, argument)));
    }
    given
}

fn is_same_collection(scopes: &Scopes, left: Node, right: Node) -> bool {
    if !left.is("Identifier") || !right.is("Identifier") {
        return false;
    }
    let (Some(one), Some(other)) = (variable_of(scopes, left), variable_of(scopes, right)) else {
        return false;
    };
    let given = given_variables(scopes, one);
    given_variables(scopes, other)
        .iter()
        .any(|variable| given.contains(variable))
}

fn is_split_key<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, collection: Node<'s>, delimiter: &str) -> bool {
    let Some(callee) =
        plain_member(node.node("callee")).filter(|callee| name_of(callee.node("property")).as_deref() == Some("split"))
    else {
        return false;
    };
    if !node
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .is_some_and(|argument| is_text(argument, delimiter))
    {
        return false;
    }
    let definitions = callee
        .node("object")
        .filter(|object| object.is("Identifier"))
        .map(|object| defs(scopes, object))
        .unwrap_or_default();
    let [definition] = definitions.as_slice() else {
        return false;
    };
    iterated_by(definition)
        .and_then(iterated_collection)
        .is_some_and(|iterated| is_same_collection(scopes, collection, iterated))
}

pub fn is_path_key<'s>(scopes: &Scopes<'_, 's>, collection: Node<'s>, key: Node<'s>) -> bool {
    let Some(extension) = resolve_constant(scopes, Some(key)).and_then(extension_of) else {
        return false;
    };
    is_kept_as(scopes, key, &extension.property)
        && key
            .view
            .nodes()
            .filter(|node| node.is("CallExpression"))
            .any(|node| is_split_key(scopes, node, collection, &extension.delimiter))
}

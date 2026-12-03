//! `react-no-effect-event-handling`: a prop callback (`onSave`, `props.onChange`, or one held in a `useRef`) called
//! from an effect that reacts to a change.
use super::{argument, dependencies::prefixed};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::{defs_of, hook_name, is_effect_callback, is_function, name_of, runs_once};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const RULE: &str = "react-no-effect-event-handling";

fn is_parameter(scopes: &Scopes, identifier: Node) -> bool {
    defs_of(scopes, identifier).is_some_and(|definitions| definitions.iter().any(|definition| definition.kind == DefKind::Parameter))
}

fn is_prop_definition(scopes: &Scopes, definition: &Def) -> bool {
    if definition.kind == DefKind::Parameter {
        return true;
    }
    let pattern = definition.node.node("id").is_some_and(|id| id.is("ObjectPattern"));
    let init = definition.node.node("init").filter(|init| init.is("Identifier"));
    definition.kind == DefKind::Variable && pattern && init.is_some_and(|init| is_parameter(scopes, init))
}

fn prop_definition<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Def<'s>> {
    defs_of(scopes, identifier)?.into_iter().find(|definition| is_prop_definition(scopes, definition))
}

fn destructured_key(binding: Node) -> Option<String> {
    let target = binding.parent().filter(|parent| parent.is("AssignmentPattern")).unwrap_or(binding);
    let property = target.parent().filter(|property| property.is("Property") && property.node("value") == Some(target) && !property.flag("computed"));
    match property.and_then(|property| property.node("key")).filter(|key| key.is("Identifier")) {
        Some(key) => name_of(Some(key)),
        None => name_of(Some(binding)),
    }
}

fn function_name(function: Node) -> Option<String> {
    if let Some(id) = function.node("id") {
        return name_of(Some(id));
    }
    let declarator = function.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier")).and_then(|id| name_of(Some(id)))
}

fn owner_function<'s>(scopes: &Scopes<'_, 's>, definition: &Def<'s>) -> Option<Node<'s>> {
    if definition.kind == DefKind::Parameter {
        return Some(definition.node);
    }
    let init = definition.node.node("init").filter(|init| definition.kind == DefKind::Variable && init.is("Identifier"))?;
    defs_of(scopes, init)?.into_iter().next().map(|found| found.node)
}

fn is_hook_input(scopes: &Scopes, definition: &Def) -> bool {
    owner_function(scopes, definition).is_some_and(|owner| {
        let name = function_name(owner).unwrap_or_default();
        name.strip_prefix("use").and_then(|rest| rest.chars().next()).is_some_and(|first| first.is_ascii_uppercase() || first.is_ascii_digit())
    })
}

fn is_callback_prop(scopes: &Scopes, definition: &Def) -> bool {
    let named = definition.name.is("Identifier") && destructured_key(definition.name).is_some_and(|key| prefixed(&key, "on"));
    named || !is_hook_input(scopes, definition)
}

fn member_callback_name(scopes: &Scopes, callee: Node) -> Option<String> {
    let object = callee.node("object").filter(|object| callee.is("MemberExpression") && !callee.flag("computed") && object.is("Identifier"))?;
    let name = name_of(callee.node("property")).filter(|name| prefixed(name, "on"))?;
    prop_definition(scopes, object).map(|_| name)
}

/// `constantInitializer`: the initializer of a `const` the name's first definition declares.
fn constant_initializer<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let definition = defs_of(scopes, identifier)?.into_iter().next()?;
    let constant = definition.kind == DefKind::Variable && definition.node.parent().and_then(|declaration| declaration.text("kind")).as_deref() == Some("const");
    definition.node.node("init").filter(|_| constant)
}

fn held_callback<'s>(scopes: &Scopes<'_, 's>, callee: Node<'s>) -> Option<Node<'s>> {
    let current = callee.is("MemberExpression") && !callee.flag("computed") && name_of(callee.node("property")).as_deref() == Some("current");
    let object = callee.node("object").filter(|object| current && object.is("Identifier"))?;
    let init = constant_initializer(scopes, object).filter(|init| init.is("CallExpression"))?;
    let is_ref = init.node("callee").and_then(|callee| hook_name(scopes, callee)).as_deref() == Some("useRef");
    if !is_ref || init.list("arguments").len() != 1 {
        return None;
    }
    argument(init, 0).filter(|argument| !argument.is("SpreadElement"))
}

fn prop_callback_name(scopes: &Scopes, callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        let definition = prop_definition(scopes, callee)?;
        return if is_callback_prop(scopes, &definition) { name_of(Some(callee)) } else { None };
    }
    member_callback_name(scopes, callee)
}

fn called_callback_name(scopes: &Scopes, callee: Node) -> Option<String> {
    match held_callback(scopes, callee) {
        Some(held) => prop_callback_name(scopes, held),
        None => prop_callback_name(scopes, callee),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(name) = node.node("callee").and_then(|callee| called_callback_name(scopes, callee)) else { continue };
        let Some(enclosing) = node.ancestors().find(|ancestor| is_function(*ancestor)) else { continue };
        let reacts = is_effect_callback(scopes, enclosing) && enclosing.parent().is_some_and(|call| !runs_once(call));
        if reacts {
            found.push((node, name));
        }
    }
    for (node, name) in found {
        let message = format!("Do not call `{name}` from an effect to react to a change: call it in the event handler that causes the change (`onSubmit` calls `onSave(value)`). An exception fits only when this effect synchronizes with an external system.");
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}

use super::caught_variables::{declared, reference_ranges, references_catch};
use super::wrapper_options::{Wrapper, argument, matching_wrapper, wrappers};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::{adding_property, appending_argument, is_plain_object, key_name};
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashMap;

const RULE: &str = "preserve-error-cause";
const EXCEPTION_ROUTE: &str = " An exception fits only when the original failure is deliberately dropped.";
const LOST_CAUSE: &str =
    "Preserve the original cause when wrapping a caught failure: `new AppError(message, { cause: error })`.";
const BINDING_LESS: &str = "This catch has no binding, so the new failure loses the original cause. Bind it and pass it on: `catch (error) { throw new AppError(message, { cause: error }); }`.";

fn key_is_cause(key: Node) -> bool {
    match key.name() {
        Some(name) => name == "cause",
        None => key.is("Literal") && key.text("value").as_deref() == Some("cause"),
    }
}

fn has_cause_property(options: Option<Node>, caught: &[(u32, u32)]) -> bool {
    let Some(options) = options.filter(|options| options.is("ObjectExpression")) else {
        return false;
    };
    options.nodes("properties").into_iter().any(|property| {
        property.is("Property")
            && property.node("key").is_some_and(key_is_cause)
            && property
                .node("value")
                .is_some_and(|value| references_catch(caught, value))
    })
}

fn is_caught_value(argument: Node, caught: &[(u32, u32)]) -> bool {
    let values = if argument.is("ArrayExpression") {
        argument.list("elements")
    } else {
        vec![Some(argument)]
    };
    values
        .into_iter()
        .flatten()
        .any(|value| value.is("Identifier") && references_catch(caught, value))
}

fn preserves_cause(wrapper: &Wrapper, node: Node, caught: &[(u32, u32)]) -> bool {
    if let Some(position) = wrapper.options_index {
        return has_cause_property(argument(node, position), caught);
    }
    node.nodes("arguments")
        .into_iter()
        .any(|argument| has_cause_property(Some(argument), caught) || is_caught_value(argument, caught))
}

fn is_promise_reject(call: Node) -> bool {
    let Some(callee) = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    let object = callee.node("object");
    !callee.flag("computed")
        && object.is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("Promise"))
        && callee.node("property").and_then(|property| property.name()).as_deref() == Some("reject")
}

fn is_thrown_local(scopes: &Scopes, declarator: Node) -> bool {
    let Some(id) = declarator.node("id") else { return false };
    declared(scopes, id, declarator).into_iter().any(|symbol| {
        scopes.references(symbol).iter().any(|reference| {
            reference
                .identifier
                .parent()
                .is_some_and(|parent| parent.is("ThrowStatement"))
        })
    })
}

fn is_thrown(scopes: &Scopes, node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("ThrowStatement") {
        return true;
    }
    if is_promise_reject(parent) {
        return argument(parent, 0) == Some(node);
    }
    parent.is("VariableDeclarator") && parent.node("init") == Some(node) && is_thrown_local(scopes, parent)
}

/// `causeFix`: `{ cause: error }` added as the wrapper's options, when the catch binds a plain name.
fn cause_fix(context: &Context, scopes: &Scopes, wrapper: &Wrapper, node: Node, handler: Node) -> Option<Edit> {
    let param = handler.node("param").filter(|param| param.is("Identifier"))?;
    let index = wrapper.options_index?;
    let arguments = node.list("arguments");
    if arguments.iter().flatten().any(|argument| argument.is("SpreadElement")) {
        return None;
    }
    let name = param.name()?;
    let bound = declared(scopes, param, handler);
    if !scopes
        .variable_by_name(&name, node.start())
        .is_some_and(|symbol| bound.contains(&symbol))
    {
        return None;
    }
    let cause = format!("cause: {name}");
    let Some(options) = argument(node, index) else {
        return if arguments.len() == index {
            appending_argument(context, node, &format!("{{ {cause} }}"))
        } else {
            None
        };
    };
    if !is_plain_object(Some(options))
        || options
            .nodes("properties")
            .into_iter()
            .any(|property| key_name(property).as_deref() == Some("cause"))
    {
        return None;
    }
    adding_property(context, options, &cause)
}

/// The caught reference ranges of each catch clause (by start), collected once however many wrappers it holds.
type CaughtRanges = HashMap<u32, Vec<(u32, u32)>>;

fn cause_report(
    scopes: &Scopes,
    wrapper: &Wrapper,
    node: Node,
    handler: Node,
    cache: &mut CaughtRanges,
) -> Option<String> {
    let param = handler.node("param");
    let caught = cache.entry(handler.start()).or_insert_with(|| {
        let bound = param.map(|param| declared(scopes, param, handler)).unwrap_or_default();
        reference_ranges(scopes, &bound)
    });
    let thrown = is_thrown(scopes, node);
    if thrown && param.is_none() {
        return Some(format!("{BINDING_LESS}{EXCEPTION_ROUTE}"));
    }
    let wraps_caught = wrapper.classification_index.is_some() || thrown || references_catch(caught, node);
    (wraps_caught && !preserves_cause(wrapper, node, caught)).then(|| format!("{LOST_CAUSE}{EXCEPTION_ROUTE}"))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let configured = wrappers(context);
    let mut found = Vec::new();
    let mut cache = CaughtRanges::new();
    for node in view.nodes().filter(|node| node.is("NewExpression")) {
        let Some(wrapper) = matching_wrapper(&configured, node) else {
            continue;
        };
        let Some(handler) = node.ancestors().find(|ancestor| ancestor.is("CatchClause")) else {
            continue;
        };
        if let Some(message) = cause_report(scopes, &wrapper, node, handler, &mut cache) {
            let fix = if message.starts_with(LOST_CAUSE) {
                cause_fix(context, scopes, &wrapper, node, handler)
            } else {
                None
            };
            found.push((node.start(), node.end(), message, Fixes::fix(fix.into_iter().collect())));
        }
    }
    for (start, end, message, fixes) in found {
        context.report_fixing(RULE, (start, Some(end)), message, &fixes);
    }
}

//! `react-web-api/no-leaked-event-listener`: an `addEventListener` in an effect's setup with no matching
//! `removeEventListener` in its cleanup, and inline listener functions.
use super::values::{big_number, from_react_native, resolve, resolve_origin, same, value_equal};
use super::{Phase, callee_name, give_up, names_an_effect, phase_of, unwrap};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::static_value::coerce::truthy;
use crate::typescript::rules::support::static_value::static_value;
use crate::typescript::rules::support::view::{Node, Value};

pub const RULE: &str = "react-web-api/no-leaked-event-listener";
const ADD: &str = "addEventListener";
const REMOVE: &str = "removeEventListener";
const LEAKED: &str =
    "An 'addEventListener' in 'useEffect' should have a corresponding 'removeEventListener' in its cleanup function.";
const MAX_HOPS: usize = 256;

#[derive(Default)]
struct Options {
    capture: bool,
    signal: bool,
}

struct Entry<'s> {
    call: Node<'s>,
    callee: Node<'s>,
    kind: Node<'s>,
    listener: Node<'s>,
    options: Options,
    phase: Phase,
}

pub fn check(context: &mut Context) {
    let text = context.file.text;
    if !text.contains(ADD) || !names_an_effect(text) {
        return;
    }
    let Some((view, scopes)) = context.estree else { return };
    let (mut added, mut removed) = (Vec::new(), Vec::new());
    for call in view.program().subtree().filter(|node| node.is("CallExpression")) {
        let Some(method) = callee_name(call).filter(|name| name == ADD || name == REMOVE) else {
            continue;
        };
        let Some((phase, _)) = phase_of(call) else { continue };
        let Some(callee) = call.node("callee").map(unwrap) else {
            continue;
        };
        let object = callee
            .node("object")
            .filter(|object| callee.is("MemberExpression") && object.is("Identifier"));
        if method == ADD
            && object
                .and_then(|object| object.name())
                .is_some_and(|name| from_react_native(scopes, &name, call))
        {
            continue;
        }
        let arguments = call.nodes("arguments");
        let (Some(kind), Some(listener)) = (arguments.first().copied(), arguments.get(1).copied()) else {
            continue;
        };
        let options = arguments
            .get(2)
            .map(|options| options_of(scopes, *options))
            .unwrap_or_default();
        if is_function(listener) && !options.signal {
            context.report_range(
                RULE,
                listener.start(),
                Some(listener.end()),
                format!("A/an '{method}' should not have an inline listener function."),
            );
        }
        let entry = Entry {
            call,
            callee,
            kind,
            listener,
            options,
            phase,
        };
        if method == ADD {
            added.push(entry)
        } else {
            removed.push(entry)
        }
    }
    for entry in added.iter().filter(|entry| !entry.options.signal) {
        if !removed.iter().any(|removal| inverse(scopes, entry, removal)) {
            context.report_range(RULE, entry.call.start(), Some(entry.call.end()), LEAKED.to_string());
        }
    }
}

/// `isInverseEntry`.
fn inverse(scopes: &Scopes, added: &Entry, removed: &Entry) -> bool {
    if added.phase != Phase::Setup || removed.phase != Phase::Cleanup {
        return false;
    }
    let objects = added.callee.is("MemberExpression") && removed.callee.is("MemberExpression");
    objects
        && added
            .callee
            .node("object")
            .zip(removed.callee.node("object"))
            .is_some_and(|(a, b)| same(a, b))
        && same(added.listener, removed.listener)
        && value_equal(scopes, added.kind, removed.kind)
        && added.options.capture == removed.options.capture
}

/// `getOptions`: the third argument's `capture`, and whether it gives a `signal`.
fn options_of(scopes: &Scopes, node: Node) -> Options {
    match node.kind() {
        "Identifier" => resolve(scopes, node)
            .filter(|init| init.is("ObjectExpression"))
            .map(|init| options_of(scopes, init))
            .unwrap_or_default(),
        "Literal" => Options {
            capture: literal_truthy(node),
            signal: false,
        },
        "ObjectExpression" => {
            let properties = node.nodes("properties");
            let capture = find_property(&properties, "capture")
                .and_then(|property| property.node("value"))
                .is_some_and(|value| {
                    if value.is("Literal") {
                        literal_truthy(value)
                    } else {
                        static_value(scopes, value).is_some_and(|found| truthy(&found))
                    }
                });
            let signal = find_property(&properties, "signal")
                .and_then(|property| property.node("value"))
                .is_some_and(|value| signal_given(scopes, value));
            Options { capture, signal }
        }
        _ => Options::default(),
    }
}

/// `Boolean(literal.value)`, with typescript-estree's values: a regular expression is an object, a bigint a number.
fn literal_truthy(node: Node) -> bool {
    if node.has("bigint") {
        return node
            .text("bigint")
            .is_none_or(|digits| big_number(&digits).is_none_or(|number| number != 0));
    }
    if node.has("regex") {
        return !node.is_null_value();
    }
    match node.get("value") {
        Value::Bool(flag) => flag,
        Value::Number(number) => number != 0.0 && !number.is_nan(),
        value @ Value::Text(..) => node.view.utf16(value).is_some_and(|units| !units.is_empty()),
        _ => false,
    }
}

/// `Extract.findProperty`: a property by its plain name, also inside spread object literals.
fn find_property<'s>(properties: &[Node<'s>], name: &str) -> Option<Node<'s>> {
    properties.iter().find_map(|property| match property.kind() {
        "Property" if property_name_min(*property).as_deref() == Some(name) => Some(*property),
        "SpreadElement" => property
            .node("argument")
            .filter(|argument| argument.is("ObjectExpression"))
            .and_then(|argument| find_property(&argument.nodes("properties"), name)),
        _ => None,
    })
}

/// `Extract.getPropertyName(property)`: a key written as a plain name.
fn property_name_min(property: Node) -> Option<String> {
    let key = unwrap(property.node("key")?);
    (key.is("Identifier") && !property.flag("computed"))
        .then(|| key.name().map(|name| name.into_owned()))
        .flatten()
}

/// `getSignalValueExpression(...) != null`.
fn signal_given(scopes: &Scopes, node: Node) -> bool {
    let mut current = node;
    for _ in 0..MAX_HOPS {
        match current.kind() {
            "MemberExpression" => return true,
            "Identifier" => {
                let Some(origin) = resolve_origin(scopes, current).map(unwrap) else {
                    return false;
                };
                if is_function(origin) {
                    return true;
                }
                current = origin;
            }
            _ => return false,
        }
    }
    give_up(false)
}

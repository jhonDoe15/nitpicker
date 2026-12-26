//! `react-x/purity`: calls to known impure functions and constructors during render, outside `key` attributes as the
//! preset filters them (`purity-outside-keys.mts`).
use super::components::{components, hint, hooks};
use super::{defs_of, enclosing_function, is_identifier, member_chain, property_name, text_of, variable};
use crate::typescript::rules::Context;
use crate::typescript::rules::react_x::unwrap;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

pub const RULE: &str = "react-x/purity";

const WINDOW: &[&str] = &[
    "addEventListener",
    "alert",
    "blur",
    "cancelAnimationFrame",
    "cancelIdleCallback",
    "clearInterval",
    "clearTimeout",
    "close",
    "confirm",
    "dispatchEvent",
    "fetch",
    "focus",
    "getComputedStyle",
    "getSelection",
    "matchMedia",
    "moveBy",
    "moveTo",
    "open",
    "postMessage",
    "print",
    "prompt",
    "queueMicrotask",
    "removeEventListener",
    "reportError",
    "requestAnimationFrame",
    "requestIdleCallback",
    "resizeBy",
    "resizeTo",
    "scroll",
    "scrollBy",
    "scrollTo",
    "setInterval",
    "setTimeout",
    "stop",
    "structuredClone",
];
const STORAGE: &[&str] = &["clear", "getItem", "key", "removeItem", "setItem"];
const IMPURE: &[(&str, &[&str])] = &[
    (
        "Atomics",
        &[
            "add",
            "and",
            "compareExchange",
            "exchange",
            "load",
            "notify",
            "or",
            "store",
            "sub",
            "wait",
            "waitAsync",
            "xor",
        ],
    ),
    ("caches", &["delete", "has", "keys", "match", "open"]),
    ("clipboard", &["read", "readText", "write", "writeText"]),
    ("cookieStore", &["delete", "get", "getAll", "set"]),
    ("crypto", &["getRandomValues", "randomUUID"]),
    ("Date", &["now"]),
    (
        "document",
        &[
            "adoptNode",
            "append",
            "close",
            "createAttribute",
            "createAttributeNS",
            "createCDATASection",
            "createComment",
            "createDocumentFragment",
            "createDocumentType",
            "createElement",
            "createElementNS",
            "createEvent",
            "createNodeIterator",
            "createProcessingInstruction",
            "createRange",
            "createTextNode",
            "createTreeWalker",
            "elementFromPoint",
            "elementsFromPoint",
            "execCommand",
            "exitFullscreen",
            "exitPictureInPicture",
            "exitPointerLock",
            "getAnimations",
            "getElementById",
            "getElementsByClassName",
            "getElementsByName",
            "getElementsByTagName",
            "getElementsByTagNameNS",
            "getSelection",
            "hasFocus",
            "importNode",
            "open",
            "prepend",
            "querySelector",
            "querySelectorAll",
            "replaceChildren",
            "requestStorageAccess",
            "startViewTransition",
            "write",
            "writeln",
        ],
    ),
    ("globalThis", WINDOW),
    ("history", &["back", "forward", "go", "pushState", "replaceState"]),
    ("indexedDB", &["databases", "deleteDatabase", "open"]),
    ("localStorage", STORAGE),
    ("location", &["assign", "reload", "replace"]),
    ("Math", &["random"]),
    (
        "navigation",
        &[
            "back",
            "forward",
            "navigate",
            "reload",
            "traverseTo",
            "updateCurrentEntry",
        ],
    ),
    (
        "navigator",
        &[
            "canShare",
            "getBattery",
            "getGamepads",
            "getUserMedia",
            "javaEnabled",
            "registerProtocolHandler",
            "requestMediaKeySystemAccess",
            "requestMIDIAccess",
            "sendBeacon",
            "share",
            "vibrate",
        ],
    ),
    ("Notification", &["requestPermission"]),
    (
        "Object",
        &[
            "assign",
            "defineProperties",
            "defineProperty",
            "freeze",
            "preventExtensions",
            "seal",
            "setPrototypeOf",
        ],
    ),
    (
        "performance",
        &[
            "clearMarks",
            "clearMeasures",
            "getEntries",
            "getEntriesByName",
            "getEntriesByType",
            "mark",
            "measure",
            "now",
        ],
    ),
    (
        "process",
        &[
            "abort",
            "chdir",
            "cpuUsage",
            "emitWarning",
            "exit",
            "hrtime",
            "kill",
            "memoryUsage",
            "nextTick",
            "send",
            "stderr",
            "stdout",
        ],
    ),
    (
        "Reflect",
        &[
            "defineProperty",
            "deleteProperty",
            "preventExtensions",
            "set",
            "setPrototypeOf",
        ],
    ),
    ("scheduler", &["postTask", "yield"]),
    ("sessionStorage", STORAGE),
    ("URL", &["createObjectURL", "revokeObjectURL"]),
    ("window", WINDOW),
];
const PURE_OBJECTS: [&str; 11] = [
    "Array",
    "Atomics",
    "BigInt",
    "Date",
    "globalThis",
    "JSON",
    "Math",
    "Number",
    "Object",
    "Reflect",
    "String",
];
const IMPURE_CONSTRUCTORS: [&str; 23] = [
    "Audio",
    "AudioContext",
    "BroadcastChannel",
    "Date",
    "EventSource",
    "FileReader",
    "Image",
    "IntersectionObserver",
    "MediaRecorder",
    "MediaSource",
    "MediaStream",
    "MessageChannel",
    "MutationObserver",
    "Notification",
    "OfflineAudioContext",
    "PerformanceObserver",
    "ReportingObserver",
    "ResizeObserver",
    "RTCPeerConnection",
    "SharedWorker",
    "WebSocket",
    "Worker",
    "XMLHttpRequest",
];

const MESSAGE: &str = "Do not call '{name}' during render. Components and hooks must be pure. Move this call into an \
                       event handler, effect, or state initializer.";

struct Builtin {
    object: String,
    property: Option<String>,
}

fn is_impure(object: &str, property: &str) -> bool {
    IMPURE
        .iter()
        .any(|(name, members)| *name == object && members.contains(&property))
}

/// `isCatalogObject`.
fn is_catalog(name: &str) -> bool {
    IMPURE.iter().any(|(object, _)| *object == name) || PURE_OBJECTS.contains(&name)
}

/// `resolveBuiltinMember`: `window.Math.random` as the object `Math` and the property `random`.
fn builtin_member(scopes: &Scopes, node: Node, seen: &mut Vec<String>) -> Option<Builtin> {
    let chain = member_chain(node);
    let (root, segments) = chain.split_first()?;
    if !is_identifier(*root, None)
        || segments.is_empty()
        || !segments.iter().all(|segment| is_identifier(*segment, None))
    {
        return None;
    }
    let resolved = builtin_name(scopes, *root, seen)?;
    let mut object = resolved.property.unwrap_or(resolved.object);
    let names: Vec<String> = segments
        .iter()
        .filter_map(|segment| segment.name().map(Cow::into_owned))
        .collect();
    if is_catalog(&object) {
        for name in &names[..names.len() - 1] {
            if !is_catalog(name) {
                break;
            }
            object.clone_from(name);
        }
    }
    Some(Builtin {
        object,
        property: names.last().cloned(),
    })
}

/// `getDestructuredPropertyName`.
fn destructured_key(pattern: Node, name: Node) -> Option<String> {
    for property in pattern
        .nodes("properties")
        .into_iter()
        .filter(|property| property.is("Property"))
    {
        let value = property.node("value")?;
        let target = if value.is("AssignmentPattern") {
            value.node("left")
        } else {
            Some(value)
        };
        if target == Some(name) {
            return property_name(property);
        }
    }
    None
}

/// `resolveBuiltinObjectName`: the global object a name stands for, through aliases and destructuring.
fn builtin_name(scopes: &Scopes, node: Node, seen: &mut Vec<String>) -> Option<Builtin> {
    let name = node.name()?.into_owned();
    if seen.contains(&name) {
        return None;
    }
    seen.push(name.clone());
    let global = || {
        Some(Builtin {
            object: name.clone(),
            property: None,
        })
    };
    let Some(symbol) = variable(scopes, node) else {
        return global();
    };
    let Some(definition) = defs_of(scopes, symbol).into_iter().next() else {
        return global();
    };
    let init = definition
        .node
        .node("init")
        .filter(|_| definition.kind == DefKind::Variable)?;
    let init = unwrap(init);
    let resolved = if init.is("Identifier") {
        builtin_name(scopes, init, seen)
    } else if init.is("MemberExpression") {
        builtin_member(scopes, init, seen)
    } else {
        None
    }?;
    let id = definition.node.node("id")?;
    match id.kind() {
        "ObjectPattern" => {
            let key = destructured_key(id, definition.name)?;
            Some(Builtin {
                object: resolved.property.unwrap_or(resolved.object),
                property: Some(key),
            })
        }
        "ArrayPattern" => None,
        _ => Some(resolved),
    }
}

fn impure_call(scopes: &Scopes, call: Node) -> bool {
    let Some(callee) = call.node("callee").map(unwrap) else {
        return false;
    };
    if callee.is("Identifier") {
        return match builtin_name(scopes, callee, &mut Vec::new()) {
            Some(Builtin {
                object,
                property: Some(property),
            }) => is_impure(&object, &property),
            Some(Builtin { object, property: None }) => is_impure("globalThis", &object),
            None => false,
        };
    }
    if !callee.is("MemberExpression")
        || !callee
            .node("property")
            .is_some_and(|property| is_identifier(property, None))
    {
        return false;
    }
    match builtin_member(scopes, callee, &mut Vec::new()) {
        Some(Builtin {
            object,
            property: Some(property),
        }) => is_impure(&object, &property),
        _ => false,
    }
}

fn impure_construction(scopes: &Scopes, new: Node) -> bool {
    let Some(callee) = new.node("callee").map(unwrap).filter(|callee| callee.is("Identifier")) else {
        return false;
    };
    let Some(resolved) = builtin_name(scopes, callee, &mut Vec::new()) else {
        return false;
    };
    let constructor = match resolved.property {
        Some(property) if is_catalog(&resolved.object) => property,
        _ => resolved.object,
    };
    IMPURE_CONSTRUCTORS.contains(&constructor.as_str())
        && !(constructor == "Date" && !new.nodes("arguments").is_empty())
}

/// `inKeyAttribute` of the preset: the closest attribute around the node is the element's first `key` attribute.
fn in_key_attribute(node: Node) -> bool {
    let Some(attribute) = node.ancestors().find(|ancestor| ancestor.is("JSXAttribute")) else {
        return false;
    };
    let Some(opening) = attribute.parent() else {
        return false;
    };
    let first_key = opening.nodes("attributes").into_iter().find(|candidate| {
        candidate.is("JSXAttribute")
            && candidate
                .node("name")
                .is_some_and(|name| name.is("JSXIdentifier") && name.name().as_deref() == Some("key"))
    });
    first_key == Some(attribute)
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut renders = components(context, hint::DEFAULT);
    renders.extend(hooks(context));
    let mut found = Vec::new();
    for node in view.nodes() {
        let impure = match node.kind() {
            "CallExpression" => impure_call(scopes, node),
            "NewExpression" => impure_construction(scopes, node),
            _ => false,
        };
        if impure
            && enclosing_function(node).is_some_and(|function| renders.contains(&function))
            && !in_key_attribute(node)
        {
            found.push(node);
        }
    }
    for node in found {
        let message = MESSAGE.replace("{name}", &text_of(context, node));
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}

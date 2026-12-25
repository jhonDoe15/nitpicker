//! Calls that may follow an answer: logging, metrics, clean-up, closing the answer, and calls that only give a value.
use super::super::File;
use super::super::answers::response;
use super::super::conditions::{bare, is_nullish, plain_text};
use crate::typescript::rules::handlers::walk::named_member;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;

const LOGGERS: [&str; 6] = ["console", "logger", "log", "winston", "debug", "logging"];
const METRICS: [&str; 3] = ["inc", "dec", "observe"];
const METRIC_OBJECTS: [&str; 3] = ["metrics", "statsd", "telemetry"];
const CLEAN_UPS: [&str; 10] = [
    "release",
    "close",
    "closeSync",
    "end",
    "off",
    "removeListener",
    "removeAllListeners",
    "removeEventListener",
    "$disconnect",
    "endSession",
];
const CLEAN_UP_NAMES: [&str; 9] = [
    "cleanup",
    "clean_up",
    "teardown",
    "dispose",
    "release",
    "releaselock",
    "releaseconnection",
    "releaseclient",
    "unlock",
];
/// What holds a connection: closing it is clean-up, while `user.destroy()` removes a record.
const CONNECTIONS: [&str; 8] = [
    "client",
    "agent",
    "server",
    "pool",
    "conn",
    "connection",
    "db",
    "mongoose",
];
const LABELLED: [&str; 2] = ["node", "self"];
const TIMER_ENDS: [&str; 3] = ["clearTimeout", "clearInterval", "clearImmediate"];
const DROPPED: [&str; 7] = ["req", "res", "conn", "request", "response", "socket", "stream"];
const REMOVERS: [&str; 5] = ["unlink", "unlinkSync", "rm", "rmSync", "remove"];
const REQUESTS: [&str; 2] = ["req", "request"];
const VALUE_ROOTS: [&str; 8] = [
    "Math",
    "Number",
    "String",
    "Boolean",
    "Date",
    "Object",
    "Array",
    "performance",
];
const VALUE_CALLS: [&str; 4] = ["parseInt", "parseFloat", "JSON.stringify", "encodeURIComponent"];
const VALUE_OBJECTS: [&str; 6] = ["Date", "Map", "Set", "Error", "URL", "URLSearchParams"];
const CHANGERS: [&str; 5] = [
    "Object.assign",
    "Object.defineProperty",
    "Object.defineProperties",
    "Object.setPrototypeOf",
    "Object.freeze",
];

/// The names of a chain of members and calls, from the last object inwards: `socket`, `req` for `req.socket.destroy`.
fn objects(callee: Node) -> Vec<String> {
    let mut names = Vec::new();
    let mut link = callee
        .node("object")
        .filter(|_| callee.is("MemberExpression"))
        .map(bare);
    while let Some(node) = link {
        let name = if node.is("Identifier") {
            node.name().map(|name| name.into_owned())
        } else {
            named_member(node)
        };
        names.extend(name.map(|name| name.trim_start_matches('_').to_ascii_lowercase()));
        let field = if node.is("CallExpression") { "callee" } else { "object" };
        link = node
            .node(field)
            .filter(|_| node.is("CallExpression") || node.is("MemberExpression"))
            .map(bare);
    }
    names
}

fn is_logging(callee: Node) -> bool {
    let bare_name = callee
        .name()
        .filter(|_| callee.is("Identifier"))
        .map(|name| name.into_owned());
    bare_name
        .into_iter()
        .chain(objects(callee))
        .any(|name| LOGGERS.contains(&name.as_str()))
}

fn is_clean_up(name: &str) -> bool {
    let cleans = name.strip_prefix("clean").is_some_and(|rest| {
        rest.is_empty() || rest.starts_with(|first: char| first == '_' || first.is_ascii_uppercase())
    });
    cleans || CLEAN_UP_NAMES.contains(&name.to_ascii_lowercase().as_str())
}

/// `client.destroy()`, `db.disconnect()`: a call that lets go of a connection.
fn lets_go(method: &str, objects: &[String], call: Node) -> bool {
    let is_connection = || {
        objects
            .first()
            .is_some_and(|name| CONNECTIONS.iter().any(|connection| name.ends_with(connection)))
    };
    match method {
        "destroy" => drops_connection(objects) || (call.nodes("arguments").is_empty() && is_connection()),
        "disconnect" => drops_connection(objects) || is_connection(),
        _ => false,
    }
}

/// The label under a Node-RED node: `node.status({ fill: 'red' })`.
fn shows_status(callee: Node, call: Node) -> bool {
    let is_node = callee.node("object").map(bare).is_some_and(|object| {
        object.is("ThisExpression") || LABELLED.iter().any(|name| is_identifier(Some(object), name))
    });
    let is_label = call
        .nodes("arguments")
        .first()
        .is_some_and(|first| first.is("ObjectExpression"));
    is_node && is_label
}

fn drops_connection(objects: &[String]) -> bool {
    objects.first().is_some_and(|name| {
        DROPPED.contains(&name.as_str())
            || ["socket", "stream", "connection", "request", "response"]
                .iter()
                .any(|kind| name.ends_with(kind))
    })
}

/// Whether the text is the uploaded file of a request: `req.file.path`.
fn is_upload_text(text: &str) -> bool {
    let mut parts = text.split(['.', '[']);
    parts.next().is_some_and(|root| REQUESTS.contains(&root))
        && parts.next().is_some_and(|name| matches!(name, "file" | "files"))
}

/// Whether a path is the one of the uploaded file, also through a constant.
fn is_upload<'s>(file: &File<'_, '_, 's>, path: Node<'s>) -> bool {
    if is_upload_text(&plain_text(file.text, path)) {
        return true;
    }
    let mut root = bare(path);
    while let Some(object) = root.node("object").filter(|_| root.is("MemberExpression")) {
        root = bare(object);
    }
    let declared = file
        .definition(root)
        .filter(|definition| root.is("Identifier") && definition.kind == DefKind::Variable);
    let Some(declarator) = declared.map(|definition| definition.node) else {
        return false;
    };
    let Some(init) = declarator.node("init").map(|init| plain_text(file.text, bare(init))) else {
        return false;
    };
    let is_picked = declarator.node("id").is_some_and(|id| id.is("ObjectPattern"));
    let name = root.name().unwrap_or_default();
    if is_picked {
        is_upload_text(&format!("{init}.{name}")) || is_upload_text(&init)
    } else {
        is_upload_text(&init)
    }
}

pub fn is_quiet<'s>(file: &File<'_, '_, 's>, call: Node<'s>) -> bool {
    let Some(callee) = call.node("callee").map(bare) else {
        return false;
    };
    if is_logging(callee) {
        return true;
    }
    let first = call.nodes("arguments").first().copied();
    let Some(method) = named_member(callee) else {
        let name = callee.name().filter(|_| callee.is("Identifier")).unwrap_or_default();
        let removes = REMOVERS.contains(&name.as_ref()) && first.is_some_and(|path| is_upload(file, path));
        return TIMER_ENDS.contains(&name.as_ref()) || is_clean_up(&name) || removes;
    };
    if response::sent_by(file, call, true).is_some() {
        return response::only_closes(file, call);
    }
    let objects = objects(callee);
    METRICS.contains(&method.as_str())
        || objects.iter().any(|name| METRIC_OBJECTS.contains(&name.as_str()))
        || method == "log"
        || CLEAN_UPS.contains(&method.as_str())
        || is_clean_up(&method)
        || lets_go(&method, &objects, call)
        || (method == "status" && shows_status(callee, call))
        || (REMOVERS.contains(&method.as_str()) && first.is_some_and(|path| is_upload(file, path)))
}

/// Whether a call or `new` of the language itself only gives a value.
pub fn is_value<'s>(file: &File<'_, '_, 's>, node: Node<'s>) -> bool {
    let Some(callee) = node.node("callee").map(bare) else {
        return false;
    };
    let shown = plain_text(file.text, callee);
    let root = shown.split('.').next().unwrap_or_default();
    if node.is("NewExpression") {
        return VALUE_OBJECTS.contains(&shown.as_str());
    }
    if is_nullish(callee) || CHANGERS.contains(&shown.as_str()) {
        return false;
    }
    VALUE_ROOTS.contains(&root) || VALUE_CALLS.contains(&shown.as_str())
}

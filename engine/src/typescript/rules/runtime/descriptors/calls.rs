//! How a file descriptor or `FileHandle` is opened, closed and handed on. Ported from `descriptor-calls.mts`.
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{
    ModuleBindings, imported_callee_name, module_bindings,
};

const FS_SYNC_MODULES: &[&str] = &["fs", "node:fs", "graceful-fs", "fs-extra"];
const FS_PROMISE_MODULES: &[&str] = &["fs/promises", "node:fs/promises"];
const HANDLE_USES: &[&str] = &[
    "read",
    "write",
    "readFile",
    "writeFile",
    "appendFile",
    "stat",
    "truncate",
    "sync",
    "datasync",
    "readv",
    "writev",
    "chmod",
    "chown",
    "utimes",
];

pub struct DescriptorBindings {
    fs: ModuleBindings,
    promises: ModuleBindings,
}

/// What an identifier that refers to the descriptor does with it.
#[derive(Clone, Copy, PartialEq)]
pub enum Use {
    Close,
    Use,
    Other,
}

pub fn descriptor_bindings(program: Node) -> DescriptorBindings {
    DescriptorBindings {
        fs: module_bindings(program, FS_SYNC_MODULES),
        promises: module_bindings(program, FS_PROMISE_MODULES),
    }
}

fn callee_of(call: Node) -> Option<Node> {
    call.node("callee")
}

fn via_promises_property(callee: Node, fs: &ModuleBindings) -> bool {
    let Some(object) = callee
        .node("object")
        .filter(|object| object.is("MemberExpression") && !object.flag("computed"))
    else {
        return false;
    };
    name_of(object.node("property")).as_deref() == Some("promises")
        && name_of(object.node("object")).is_some_and(|name| fs.namespaces.contains(&name))
}

pub fn is_open_sync(call: Node, bindings: &DescriptorBindings) -> bool {
    callee_of(call)
        .and_then(|callee| imported_callee_name(callee, &bindings.fs))
        .as_deref()
        == Some("openSync")
}

pub fn is_file_handle_open(call: Node, bindings: &DescriptorBindings) -> bool {
    let Some(callee) = callee_of(call) else { return false };
    if imported_callee_name(callee, &bindings.promises).as_deref() == Some("open") {
        return true;
    }
    if !callee.is("MemberExpression") || name_of(callee.node("property")).as_deref() != Some("open") {
        return false;
    }
    via_promises_property(callee, &bindings.fs)
        || callee
            .node("object")
            .filter(|object| object.is("Identifier"))
            .and_then(|object| name_of(Some(object)))
            .is_some_and(|name| bindings.fs.named.get(&name).map(String::as_str) == Some("promises"))
}

pub fn closes_descriptor(identifier: Node, bindings: &DescriptorBindings) -> bool {
    let Some(call) = identifier.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    call.list("arguments").first().copied().flatten() == Some(identifier)
        && callee_of(call)
            .and_then(|callee| imported_callee_name(callee, &bindings.fs))
            .is_some_and(|name| name == "closeSync" || name == "close")
}

fn inside_stdio(identifier: Node) -> bool {
    let holder = identifier
        .parent()
        .filter(|parent| parent.is("ArrayExpression"))
        .unwrap_or(identifier);
    holder.parent().is_some_and(|property| {
        property.is("Property")
            && property.node("value") == Some(holder)
            && name_of(property.node("key")).as_deref() == Some("stdio")
    })
}

fn is_process_stream(node: Option<Node>) -> bool {
    let Some(node) = node.filter(|node| node.is("MemberExpression")) else {
        return false;
    };
    node.node("object").is_some_and(|object| {
        object.is("MemberExpression")
            && name_of(object.node("object")).as_deref() == Some("process")
            && matches!(name_of(object.node("property")).as_deref(), Some("stdout" | "stderr"))
    })
}

pub fn in_stream_override(identifier: Node) -> bool {
    identifier.ancestors().any(|ancestor| {
        ancestor.is("AssignmentExpression")
            && is_process_stream(ancestor.node("left"))
            && ancestor.node("right").is_some_and(|right| right.contains(identifier))
    })
}

pub fn keeps_ownership(identifier: Node, bindings: &DescriptorBindings) -> bool {
    if let Some(call) = identifier.parent().filter(|call| call.is("CallExpression"))
        && call
            .list("arguments")
            .iter()
            .any(|argument| *argument == Some(identifier))
        && callee_of(call)
            .and_then(|callee| imported_callee_name(callee, &bindings.fs))
            .is_some()
    {
        return true;
    }
    inside_stdio(identifier)
}

/// `handleUse`: what an identifier does with a `FileHandle`.
pub fn handle_use(identifier: Node) -> Use {
    let Some(member) = identifier.parent().filter(|member| member.is("MemberExpression")) else {
        return Use::Other;
    };
    if member.node("object") != Some(identifier) || member.flag("computed") {
        return Use::Other;
    }
    let name = name_of(member.node("property")).unwrap_or_default();
    if name == "close" && member.parent().is_some_and(|parent| parent.is("CallExpression")) {
        return Use::Close;
    }
    if HANDLE_USES.contains(&name.as_str()) {
        Use::Use
    } else {
        Use::Other
    }
}

/// What an identifier does with a descriptor from `openSync`.
pub fn descriptor_use(identifier: Node, bindings: &DescriptorBindings) -> Use {
    if closes_descriptor(identifier, bindings) {
        Use::Close
    } else if keeps_ownership(identifier, bindings) && !in_stream_override(identifier) {
        Use::Use
    } else {
        Use::Other
    }
}

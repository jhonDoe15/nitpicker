//! `no-unclosed-file-descriptor`: a file descriptor or `FileHandle` from an open call that is dropped or never
//! closed. Ported from `no-unclosed-file-descriptor.mts`.
use super::calls::{
    DescriptorBindings, Use, descriptor_bindings, descriptor_use, handle_use, is_file_handle_open, is_open_sync,
};
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::catch_names::{declared_symbol, keep_references};
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-unclosed-file-descriptor";
const FORM: &str = " An exception fits only a descriptor that must stay open for the life of the process.";

fn never_closed(scopes: &Scopes, declarator: Node, check: impl Fn(Node) -> Use) -> bool {
    let Some(variable) = declarator.node("id").and_then(|id| declared_symbol(scopes, id)) else {
        return false;
    };
    let kinds: Vec<Use> = keep_references(scopes, variable, scopes.references_with_types(variable))
        .iter()
        .map(|reference| reference.identifier)
        .filter(|identifier| {
            !identifier
                .parent()
                .is_some_and(|parent| parent.is("VariableDeclarator") && parent.node("id") == Some(*identifier))
        })
        .map(check)
        .collect();
    !(kinds.contains(&Use::Close) || kinds.contains(&Use::Other))
}

fn declarator_of(call: Node) -> Option<Node> {
    let parent = call.parent()?;
    let awaited = if parent.is("AwaitExpression") { parent } else { call };
    let declarator = awaited
        .parent()
        .filter(|declarator| declarator.is("VariableDeclarator"))?;
    if declarator.node("init") != Some(awaited) || !declarator.node("id").is_some_and(|id| id.is("Identifier")) {
        return None;
    }
    matches!(declarator.parent()?.text("kind").as_deref(), Some("const" | "let")).then_some(declarator)
}

fn discarded(call: Node) -> bool {
    let Some(parent) = call.parent() else { return false };
    let statement = if parent.is("AwaitExpression") {
        parent.parent()
    } else {
        Some(parent)
    };
    statement.is_some_and(|statement| statement.is("ExpressionStatement"))
}

fn message_of(call: Node, bindings: &DescriptorBindings, scopes: &Scopes) -> Option<String> {
    let sync = is_open_sync(call, bindings);
    if !(sync || is_file_handle_open(call, bindings)) {
        return None;
    }
    if discarded(call) {
        return Some(format!(
            "The descriptor returned by this open call is dropped, so it stays open until the process exits and each call leaks one. To create or empty a file use writeFileSync(path, '') or await writeFile(path, ''); otherwise keep the descriptor and close it in finally.{FORM}"
        ));
    }
    let declarator = declarator_of(call)?;
    if !declarator.ancestors().any(|ancestor| {
        matches!(
            ancestor.kind(),
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
        )
    }) {
        return None;
    }
    let closed = if sync {
        never_closed(scopes, declarator, |identifier| descriptor_use(identifier, bindings))
    } else {
        never_closed(scopes, declarator, handle_use)
    };
    if !closed {
        return None;
    }
    let name = name_of(declarator.node("id")).unwrap_or_default();
    Some(format!(
        "`{name}` is opened here and never closed in this function, so every call leaks a descriptor (and a descriptor handed to spawn as stdio stays open in the parent too). Close it in try {{ ... }} finally {{ closeSync({name}); }} (or await {name}.close()), or use await using for a FileHandle.{FORM}"
    ))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let bindings = descriptor_bindings(view.program());
    let found: Vec<(u32, u32, String)> = view
        .nodes()
        .filter(|node| node.is("CallExpression"))
        .filter_map(|call| message_of(call, &bindings, scopes).map(|message| (call.start(), call.end(), message)))
        .collect();
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}

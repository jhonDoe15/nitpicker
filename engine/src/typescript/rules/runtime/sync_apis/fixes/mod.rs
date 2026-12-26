//! A synchronous file system call in an async function becomes an awaited call of its promise version, where nothing
//! relies on the function finishing without a pause.
mod callee;
mod sites;
mod twins;

use crate::typescript::rules::Context;
use crate::typescript::rules::collections::fixes::reduce::expression_text;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, is_closed_after, is_plain_object, key_name};
use crate::typescript::rules::support::fixes::imports::Importer;
use crate::typescript::rules::support::fixes::{Edit, Fixes, Suggestion};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use callee::{ModuleCallee, module_callee};
use sites::await_text::awaiting;
use sites::descriptor::may_be_descriptor;
use sites::is_safe_async_site;
use twins::{ACCESS_TWIN, First, Twin, is_node_fs, twin_of};

const EXISTS_CHECK: &str = ".then(() => true, () => false)";

fn entry_options_fit(options: Option<Node>) -> bool {
    let Some(options) = options else { return true };
    is_plain_object(Some(options))
        && options
            .nodes("properties")
            .into_iter()
            .all(|property| key_name(property).as_deref() != Some("throwIfNoEntry"))
}

fn arguments_fit<'v>(scopes: &Scopes<'_, 'v>, call: Node<'v>, twin: Twin) -> bool {
    let arguments = call.nodes("arguments");
    let Some(first) = arguments.first() else { return false };
    arguments.len() <= twin.max_arguments
        && !arguments.iter().any(|argument| argument.is("SpreadElement"))
        && match twin.first {
            First::Path => true,
            First::PathOrDescriptor => !may_be_descriptor(scopes, *first),
            First::PathWithEntryOption => entry_options_fit(arguments.get(1).copied()),
        }
}

/// The text of the call with the twin's name, before `await`, and the import it needs.
fn rewritten(context: &Context, call: Node, callee: &ModuleCallee, twin: Twin) -> Option<(String, Vec<Edit>)> {
    let arguments = if twin == ACCESS_TWIN {
        let path = call.nodes("arguments").first().copied()?;
        format!("({}){EXISTS_CHECK}", expression_text(context, path))
    } else {
        let written = call
            .node("callee")
            .filter(|callee| !is_closed_after(context, *callee))?;
        context.file.text[written.end() as usize..call.end() as usize].to_string()
    };
    let name = twin.name;
    if let Some(object) = &callee.object {
        let holder = if is_node_fs(&callee.module) { ".promises" } else { "" };
        return Some((format!("{object}{holder}.{name}{arguments}"), Vec::new()));
    }
    let sources = match callee.module.as_str() {
        "fs" => ["fs/promises", "node:fs/promises"],
        "node:fs" => ["node:fs/promises", "fs/promises"],
        _ => return None,
    };
    let import = Importer::of(context)?.name(&sources, name, &[call])?;
    Some((format!("{name}{arguments}"), import.edits()))
}

fn sync_fs_edits<'v>(context: &Context<'_, 'v>, call: Node<'v>, function: Node<'v>) -> Option<(Twin, Vec<Edit>)> {
    let (_, scopes) = context.estree?;
    let callee = module_callee(scopes, call)?;
    let twin = twin_of(&callee.module, &callee.method)?;
    let plain = !call.flag("optional")
        && call.node("typeArguments").is_none()
        && !has_comment_in(context, call.start(), call.end());
    if !plain || !is_safe_async_site(scopes, call, function) || !arguments_fit(scopes, call, twin) {
        return None;
    }
    let (expression, mut edits) = rewritten(context, call, &callee, twin)?;
    let text = awaiting(context, call, &expression)?;
    edits.push(Edit::replace(call.start(), call.end(), text));
    Some((twin, edits))
}

/// The suggestion of a blocking call in an async function.
pub fn sync_fs_fix<'v>(context: &Context<'_, 'v>, call: Node<'v>, function: Node<'v>) -> Fixes {
    let Some((twin, edits)) = sync_fs_edits(context, call, function) else {
        return Fixes::default();
    };
    let message_id = if twin == ACCESS_TWIN {
        "awaitAccess"
    } else {
        "awaitTwin"
    };
    Fixes {
        fix: Vec::new(),
        suggest: vec![Suggestion {
            message_id: message_id.to_string(),
            data: None,
            edits,
        }],
    }
}

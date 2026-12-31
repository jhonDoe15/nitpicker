//! OverlyPermissiveFilePermissionDetector and SuspiciousCommandDetector. `PosixFilePermissions.fromString` of a
//! constant that grants others anything; in a method that calls `Files.setPosixFilePermissions`, each use of an
//! `OTHERS_` permission, whether or not it reaches that call (a `case` label is no use); and `Runtime.exec` of one
//! known command text, or field or method that always gives one, that holds both `chmod` and `777`.
//!
//! Known upstream bug, not copied: FindSecBugs judges `fromString` by the last constant the method loaded, not by the
//! argument, so it reports an unknown permission text after any unrelated literal and misses one before a `---`.
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::taint::lines::{after, line as invoke_line};
use super::super::values::constant_text;
use super::Found;
use super::constants::known;
use crate::engine::source::{ancestor, named_children};
use crate::java::types::expr::Binding;
use tree_sitter::Node;

const PATTERN: &str = "OVERLY_PERMISSIVE_FILE_PERMISSION";
pub const PATTERNS: &[&str] = &[PATTERN];
pub const MARKS: &[&str] = &["PosixFilePermission", "exec"];

const MESSAGE: &str = "Overly permissive file permission can lead to privilege escalation or information leakage.";
const PERMISSION: &str = "java.nio.file.attribute.PosixFilePermission";
const OTHERS: &[&str] = &["OTHERS_READ", "OTHERS_WRITE", "OTHERS_EXECUTE"];

fn calls(context: &Context, node: Node, owner: &str, name: &str) -> bool {
    node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|found| context.text(found) == name)
        && context
            .resolver
            .resolve_call(node)
            .is_some_and(|call| call.declaring == owner)
}

/// Whether a node reads an `OTHERS_` constant of `PosixFilePermission`, qualified or statically imported.
fn others(context: &Context, node: Node) -> bool {
    let name = match node.kind() {
        "field_access" => node.child_by_field_name("field"),
        "identifier" => Some(node),
        _ => None,
    };
    name.filter(|name| OTHERS.contains(&context.text(*name))).is_some()
        && context.resolver.type_is(node, PERMISSION)
        && ancestor(node, &["switch_label"]).is_none()
        && (node.kind() == "field_access"
            || matches!(
                context.resolver.binding(node, context.text(node)),
                Some(Binding::Field(..))
            ))
}

/// Whether the call hands a permission text or a command that lets every user in.
fn grants(context: &Context, node: Node) -> bool {
    let arguments = node.child_by_field_name("arguments").map_or_default(named_children);
    let Some(first) = arguments.first().copied() else {
        return false;
    };
    if calls(
        context,
        node,
        "java.nio.file.attribute.PosixFilePermissions",
        "fromString",
    ) {
        return known(context, first).is_some_and(|text| !text.ends_with("---"));
    }
    arguments.len() <= 2
        && calls(context, node, "java.lang.Runtime", "exec")
        && constant_text(context, first)
            .or_else(|| known(context, first))
            .is_some_and(|command| command.contains("chmod") && command.contains("777"))
}

pub fn check<'a>(context: &Context<'a>, method: &Compiled<'a>, found: &mut Vec<Found<'a>>) {
    let sets = method
        .nodes
        .iter()
        .any(|node| calls(context, *node, "java.nio.file.Files", "setPosixFilePermissions"));
    for node in method.nodes.iter().copied() {
        if sets && others(context, node) {
            found.push(Found::new(PATTERN, node, after(context, node), MESSAGE));
        }
        if node.kind() == "method_invocation" && grants(context, node) {
            found.push(Found::new(PATTERN, node, invoke_line(context, node), MESSAGE));
        }
    }
}

//! Calls judged by what they are. `getName` of the file item of Commons FileUpload or Wicket, and Commons IO's
//! `FilenameUtils` methods that keep null bytes; every `Template.process` of Freemarker but one on `super`; and
//! `Velocity.evaluate` of a `Reader`, or of a text that is not known.
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::line as invoke_line;
use super::Found;
use super::constants::known;
use crate::engine::source::named_children;
use crate::java::types::expr::Call;
use tree_sitter::Node;

const UPLOAD: &str = "FILE_UPLOAD_FILENAME";
pub const FILENAMEUTILS: &str = "WEAK_FILENAMEUTILS";
const FREEMARKER: &str = "TEMPLATE_INJECTION_FREEMARKER";
const VELOCITY: &str = "TEMPLATE_INJECTION_VELOCITY";

pub const PATTERNS: &[&str] = &[UPLOAD, FILENAMEUTILS, FREEMARKER, VELOCITY];
pub const MARKS: &[&str] = &["getName", "FilenameUtils", "process", "Velocity"];

const ITEMS: &[&str] = &[
    "org.apache.commons.fileupload.FileItem",
    "org.apache.wicket.util.upload.FileItem",
];
const FILENAMES: &[&str] = &["normalize", "getExtension", "isExtension", "getName", "getBaseName"];

/// The class a call names in the class file: the one a static call is written on, else the receiver's.
pub fn owner(context: &Context, own: &str, node: Node, call: &Call) -> Option<String> {
    if !call.method.is_static {
        return written_owner(context, own, node);
    }
    let written = match node.child_by_field_name("object") {
        Some(object) => context.resolver.class_name(node, context.text(object)),
        None => context
            .resolver
            .index
            .superclasses(own)
            .contains(&call.declaring)
            .then(|| own.to_string()),
    };
    Some(written.unwrap_or_else(|| call.declaring.clone()))
}

fn on_super(node: Node) -> bool {
    node.child_by_field_name("object")
        .is_some_and(|object| object.kind() == "super")
}

pub fn check<'a>(context: &Context<'a>, own: &str, method: &Compiled<'a>, found: &mut Vec<Found<'a>>) {
    for node in method.nodes.iter().copied() {
        let Some(name) = node
            .child_by_field_name("name")
            .filter(|_| node.kind() == "method_invocation")
            .map(|name| context.text(name))
        else {
            continue;
        };
        if !matches!(name, "process" | "evaluate") && !FILENAMES.contains(&name) {
            continue;
        }
        let Some(call) = context.resolver.resolve_call(node) else {
            continue;
        };
        let Some(owner) = owner(context, own, node, &call) else {
            continue;
        };
        let arguments = node.child_by_field_name("arguments").map_or_default(named_children);
        let line = invoke_line(context, node);
        match (owner.as_str(), name) {
            (owner, "getName") if ITEMS.contains(&owner) => {
                let message = "The filename read can be tampered with by the client";
                found.push(Found::new(UPLOAD, node, line, message));
            }
            ("org.apache.commons.io.FilenameUtils", name) => {
                let message = format!("FilenameUtils.{name} doesn't filter null bytes");
                found.push(Found::new(FILENAMEUTILS, node, line, message));
            }
            ("freemarker.template.Template", "process") if !on_super(node) => {
                let message = "Potential template injection with Freemarker template";
                found.push(Found::new(FREEMARKER, node, line, message));
            }
            ("org.apache.velocity.app.Velocity", "evaluate") if arguments.len() == 4 => {
                if known(context, arguments[3]).is_none() {
                    let message = "Potential template injection with Velocity template";
                    found.push(Found::new(VELOCITY, node, line, message));
                }
            }
            _ => {}
        }
    }
}

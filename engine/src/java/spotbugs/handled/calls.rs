//! Calls judged by what they are. `getName` of the file item of Commons FileUpload or Wicket, and Commons IO's
//! `FilenameUtils` methods that keep null bytes; every `Template.process` of Freemarker but one on `super`; and
//! `Velocity.evaluate` of a `Reader`, or of a text that is not known; and `JspRuntimeLibrary.include` of a path that
//! is not a known text. And every constructor call of a class whose simple name ends in `SpelView`, in any case,
//! `super()` and `this()` included.
use super::super::Context;
use super::super::idioms::Compiled;
use super::super::idioms::encoding::written_owner;
use super::super::taint::lines::line as invoke_line;
use super::Found;
use super::constants::known;
use crate::engine::source::named_children;
use crate::java::types::expr::{Call, unwrap};
use tree_sitter::Node;

const UPLOAD: &str = "FILE_UPLOAD_FILENAME";
pub const FILENAMEUTILS: &str = "WEAK_FILENAMEUTILS";
const FREEMARKER: &str = "TEMPLATE_INJECTION_FREEMARKER";
const VELOCITY: &str = "TEMPLATE_INJECTION_VELOCITY";
pub const INCLUDE: &str = "JSP_INCLUDE";
const SPEL: &str = "SPEL_INJECTION";

pub const PATTERNS: &[&str] = &[UPLOAD, FILENAMEUTILS, FREEMARKER, VELOCITY, INCLUDE, SPEL];
pub const MARKS: &[&str] = &[
    "getName",
    "FilenameUtils",
    "process",
    "Velocity",
    "JspRuntimeLibrary",
    "SpelView",
    "SPELVIEW",
    "spelview",
];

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

/// Whether a path is a known text, which `trim` keeps known.
fn settled(context: &Context, node: Node) -> bool {
    let node = unwrap(node);
    if known(context, node).is_some() {
        return true;
    }
    node.kind() == "method_invocation"
        && node
            .child_by_field_name("name")
            .is_some_and(|name| context.text(name) == "trim")
        && node
            .child_by_field_name("object")
            .is_some_and(|object| settled(context, object))
}

/// Whether a class name as written is one of a Spring expression view.
fn view(written: &str) -> bool {
    let name = written.split('<').next().unwrap_or_default();
    let simple = name.rsplit(['.', '$']).next().unwrap_or(name).trim();
    simple.to_ascii_lowercase().ends_with("spelview")
}

fn extends_view(context: &Context, class: Node) -> bool {
    let written = match class.kind() {
        "object_creation_expression" => class.child_by_field_name("type"),
        _ => class
            .child_by_field_name("superclass")
            .and_then(|superclass| superclass.named_child(0)),
    };
    written.is_some_and(|written| view(context.text(written)))
}

fn spel<'a>(at: Node<'a>, line: usize) -> Found<'a> {
    let message = "This use of SpelView() could be vulnerable to code injection (Spring Expression)";
    Found::new(SPEL, at, line, message)
}

/// The line of the `{` of an anonymous class or a constructor body, where javac puts an implicit `super()`.
fn opening(context: &Context, holder: Node) -> usize {
    let body = holder.child_by_field_name("body").or_else(|| {
        named_children(holder)
            .into_iter()
            .find(|part| part.kind() == "class_body")
    });
    context.line(body.unwrap_or(holder))
}

/// The `super()` of the constructor javac writes for a class that declares none.
pub fn unwritten<'a>(context: &Context<'a>, class: Node<'a>, found: &mut Vec<Found<'a>>) {
    let written = class.child_by_field_name("body").is_some_and(|body| {
        named_children(body)
            .iter()
            .any(|member| member.kind() == "constructor_declaration")
    });
    if written || !extends_view(context, class) {
        return;
    }
    match class.child_by_field_name("name") {
        Some(name) => found.push(spel(class, context.line(name))),
        None => found.push(spel(class, opening(context, class))),
    }
}

/// The constructor calls of a method that build an expression view.
fn constructions<'a>(context: &Context<'a>, class: Node<'a>, method: &Compiled<'a>, found: &mut Vec<Found<'a>>) {
    let mut delegated = false;
    for node in method.nodes.iter().copied() {
        let builds = match node.kind() {
            "object_creation_expression" => {
                let anonymous = named_children(node).iter().any(|part| part.kind() == "class_body");
                !anonymous
                    && node
                        .child_by_field_name("type")
                        .is_some_and(|written| view(context.text(written)))
            }
            "explicit_constructor_invocation" => {
                delegated = true;
                let this = node
                    .child_by_field_name("constructor")
                    .is_some_and(|keyword| keyword.kind() == "this");
                match this {
                    true => class
                        .child_by_field_name("name")
                        .is_some_and(|name| view(context.text(name))),
                    false => extends_view(context, class),
                }
            }
            _ => false,
        };
        if builds {
            found.push(spel(node, invoke_line(context, node)));
        }
    }
    if method.member.kind() == "constructor_declaration" && !delegated && extends_view(context, class) {
        found.push(spel(method.member, opening(context, method.member)));
    }
}

pub fn check<'a>(context: &Context<'a>, own: &str, class: Node<'a>, method: &Compiled<'a>, found: &mut Vec<Found<'a>>) {
    constructions(context, class, method, found);
    for node in method.nodes.iter().copied() {
        let Some(name) = node
            .child_by_field_name("name")
            .filter(|_| node.kind() == "method_invocation")
            .map(|name| context.text(name))
        else {
            continue;
        };
        if !matches!(name, "process" | "evaluate" | "include") && !FILENAMES.contains(&name) {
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
            ("org.apache.jasper.runtime.JspRuntimeLibrary", "include") if arguments.len() == 5 => {
                if !settled(context, arguments[2]) {
                    let message = "Dynamic JSP inclusion could lead to arbitrary code execution";
                    found.push(Found::new(INCLUDE, node, line, message));
                }
            }
            _ => {}
        }
    }
}

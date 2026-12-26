//! The access bits javac gives a member of the source.
use super::super::processor_audit::body_members;
use crate::engine::source::Up;
use crate::java::types::compiled::{ACC_PRIVATE, ACC_STATIC};
use crate::java::types::model::{Field, Method, flag};
use tree_sitter::Node;

pub const ACC_SYNTHETIC: u16 = 0x1000;
pub const ACC_BRIDGE: u16 = 0x0040;
/// public, private, protected, static, final, volatile.
pub const FIELD_ACCESS: u16 = 0x005f;
/// public, private, protected, static, final, synchronized, native, abstract.
pub const METHOD_ACCESS: u16 = 0x053f;
pub const ACC_VARARGS: u16 = 0x0080;
pub const ACC_FINAL: u16 = 0x0010;
pub const ACC_ABSTRACT: u16 = 0x0400;
pub const ACC_PUBLIC: u16 = 0x0001;
pub const VISIBILITY: u16 = 0x0007;
pub const ACC_TRANSIENT: u16 = 0x0080;

/// Whether a class is declared inside an interface.
pub fn in_interface(declaration: Node) -> bool {
    declaration
        .up()
        .is_some_and(|holder| matches!(holder.kind(), "interface_body" | "annotation_type_body"))
}

pub fn field_access(field: &Field) -> u16 {
    let bits = [
        (flag::PUBLIC, 0x0001),
        (flag::PROTECTED, 0x0004),
        (flag::STATIC, 0x0008),
        (flag::FINAL, 0x0010),
        (flag::VOLATILE, 0x0040),
    ];
    let written = bits
        .iter()
        .filter(|(model, _)| field.flags & model != 0)
        .fold(0, |all, (_, bit)| all | bit);
    written | if field.is_private { ACC_PRIVATE } else { 0 }
}

/// The access bits javac gives a method of the source: an enum's constructors are private.
pub fn method_access(method: &Method, kind: &str, constructor: bool) -> u16 {
    let access = method.detail.access | if method.is_static { ACC_STATIC } else { 0 };
    if constructor && kind == "enum_declaration" && access & VISIBILITY == 0 {
        access | ACC_PRIVATE
    } else {
        access
    }
}

/// A class inside an interface is public, and so is the constructor javac writes for it when it declares none.
pub fn implicit_public_constructor(declaration: Node) -> bool {
    let is_constructor = |member: &Node| member.kind() == "constructor_declaration";
    in_interface(declaration) && !body_members(declaration).iter().any(is_constructor)
}

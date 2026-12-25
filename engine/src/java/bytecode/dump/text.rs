//! The text of one class for the parity check: everything the reader decodes, one fact per line.
//! `engine/parity/bytecode/Dump.java` prints the same text from ASM's tree API.
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ClassFile, Field, Method};
use crate::java::bytecode::code::{Code, Insn, Node, Operand};
use crate::java::bytecode::pool::{Const, Handle};
use std::fmt::Write;

/// A string with everything but printable ASCII escaped by UTF-16 unit, so both sides print the same bytes.
pub(super) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for unit in text.encode_utf16() {
        match unit {
            0x21..=0x7e if unit != u16::from(b'\\') => out.push(unit as u8 as char),
            _ => write!(out, "\\u{unit:04x}").unwrap(),
        }
    }
    out
}

fn optional(text: Option<&str>) -> String {
    text.map_or("-".to_string(), |text| format!("={}", escaped(text)))
}

fn list<T>(items: &[T], show: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(show).collect::<Vec<_>>().join(","))
}

fn element(value: &Element) -> String {
    match value {
        Element::Byte(value) => format!("B{value}"),
        Element::Boolean(value) => format!("Z{}", u8::from(*value)),
        Element::Char(value) => format!("C{value}"),
        Element::Short(value) => format!("S{value}"),
        Element::Int(value) => format!("I{value}"),
        Element::Long(value) => format!("J{value}"),
        Element::Float(value) => format!("F{:08x}", value.to_bits()),
        Element::Double(value) => format!("D{:016x}", value.to_bits()),
        Element::Text(text) => format!("s{}", escaped(text)),
        Element::Class(desc) => format!("c{}", escaped(desc)),
        Element::Enum(desc, name) => format!("e{}.{}", escaped(desc), escaped(name)),
        Element::Annotation(nested) => format!("@{}", annotation(nested)),
        Element::Array(values) => list(values, element),
    }
}

fn annotation(found: &Annotation) -> String {
    let values = found
        .values
        .iter()
        .map(|(name, value)| format!("{}={}", escaped(name), element(value)));
    format!("{}({})", escaped(&found.desc), values.collect::<Vec<_>>().join(","))
}

fn handle(handle: &Handle) -> String {
    let member = &handle.member;
    let interface = u8::from(member.interface);
    format!(
        "h{}:{}.{}{}:{interface}",
        handle.tag,
        escaped(&member.owner),
        escaped(&member.name),
        escaped(&member.desc)
    )
}

fn constant(value: &Const) -> String {
    match value {
        Const::Int(value) => format!("I{value}"),
        Const::Float(value) => format!("F{:08x}", value.to_bits()),
        Const::Long(value) => format!("J{value}"),
        Const::Double(value) => format!("D{:016x}", value.to_bits()),
        Const::Text(text) => format!("s{}", escaped(text)),
        Const::Class(name) => format!("t{}", escaped(name)),
        Const::MethodType(desc) => format!("m{}", escaped(desc)),
        Const::Handle(found) => handle(found),
        Const::Dynamic(dynamic) => {
            let arguments = list(&dynamic.arguments, constant);
            format!(
                "d{}:{}:{}:{arguments}",
                escaped(&dynamic.name),
                escaped(&dynamic.desc),
                handle(&dynamic.bootstrap)
            )
        }
    }
}

fn annotations(out: &mut String, indent: &str, visible: &[Annotation], invisible: &[Annotation]) {
    for (kind, found) in [("visible", visible), ("invisible", invisible)] {
        for found in found {
            writeln!(out, "{indent}annotation {kind} {}", annotation(found)).unwrap();
        }
    }
}

fn operand(insn: &Insn) -> String {
    match &insn.operand {
        Operand::None => String::new(),
        Operand::Int(value) => format!(" {value}"),
        Operand::Var(index) => format!(" {index}"),
        Operand::Type(name) => format!(" {}", escaped(name)),
        Operand::Field(member) => format!(
            " {} {} {}",
            escaped(&member.owner),
            escaped(&member.name),
            escaped(&member.desc)
        ),
        Operand::Method(member) => {
            let interface = u8::from(member.interface);
            format!(
                " {} {} {} {interface}",
                escaped(&member.owner),
                escaped(&member.name),
                escaped(&member.desc)
            )
        }
        Operand::Dynamic(call) => {
            let arguments = list(&call.arguments, constant);
            format!(
                " {} {} {} {arguments}",
                escaped(&call.name),
                escaped(&call.desc),
                handle(&call.bootstrap)
            )
        }
        Operand::Jump(target) => format!(" {target}"),
        Operand::Ldc(value) => format!(" {}", constant(value)),
        Operand::Iinc { var, by } => format!(" {var} {by}"),
        Operand::Switch(switch) if insn.opcode == crate::java::bytecode::code::opcodes::TABLESWITCH => {
            format!(
                " {} {} {} {}",
                switch.min,
                switch.max,
                switch.default,
                list(&switch.targets, u32::to_string)
            )
        }
        Operand::Switch(switch) => {
            let cases: Vec<String> = switch
                .keys
                .iter()
                .zip(&switch.targets)
                .map(|(key, target)| format!("{key}:{target}"))
                .collect();
            format!(" {} [{}]", switch.default, cases.join(","))
        }
        Operand::MultiNewArray { desc, dimensions } => format!(" {} {dimensions}", escaped(desc)),
    }
}

fn code(out: &mut String, code: &Code) {
    writeln!(out, " code {} {}", code.max_stack, code.max_locals).unwrap();
    for block in &code.try_catch {
        writeln!(
            out,
            " try {} {} {} {}",
            block.start,
            block.end,
            block.handler,
            optional(block.kind.as_deref())
        )
        .unwrap();
    }
    for local in &code.locals {
        let (name, desc, signature) = (
            escaped(&local.name),
            escaped(&local.desc),
            optional(local.signature.as_deref()),
        );
        let (start, end) = (local.start as i32, local.end as i32);
        writeln!(out, " local {name} {desc} {signature} {start} {end} {}", local.index).unwrap();
    }
    for (index, (node, line)) in code.nodes.iter().zip(code.lines()).enumerate() {
        let shown = match node {
            Node::Label => "L".to_string(),
            Node::Line { line, start } => format!("LINE {line} {start}"),
            Node::Frame { kind } => format!("FRAME {kind}"),
            Node::Insn(insn) => format!("{}{}", insn.opcode, operand(insn)),
        };
        writeln!(out, " {index} {line} {shown}").unwrap();
    }
}

fn field(out: &mut String, field: &Field) {
    let (name, desc, signature) = (
        escaped(&field.name),
        escaped(&field.desc),
        optional(field.signature.as_deref()),
    );
    let value = field.value.as_ref().map_or("-".to_string(), constant);
    writeln!(out, "field {} {name} {desc} {signature} {value}", field.access).unwrap();
    annotations(out, " ", &field.visible_annotations, &field.invisible_annotations);
}

/// The method's header, annotations and code; the caller adds the frames.
pub(super) fn method(out: &mut String, method: &Method) {
    let (name, desc, signature) = (
        escaped(&method.name),
        escaped(&method.desc),
        optional(method.signature.as_deref()),
    );
    let exceptions = list(&method.exceptions, |name| escaped(name));
    writeln!(out, "method {} {name} {desc} {signature} {exceptions}", method.access).unwrap();
    for (name, access) in &method.parameters {
        writeln!(out, " parameter {} {access}", optional(name.as_deref())).unwrap();
    }
    if let Some(value) = &method.annotation_default {
        writeln!(out, " default {}", element(value)).unwrap();
    }
    annotations(out, " ", &method.visible_annotations, &method.invisible_annotations);
    let by_parameter = [
        ("visible", &method.visible_parameter_annotations),
        ("invisible", &method.invisible_parameter_annotations),
    ];
    for (kind, lists) in by_parameter {
        for (parameter, found) in lists.iter().enumerate() {
            for found in found {
                writeln!(out, " parameter-annotation {kind} {parameter} {}", annotation(found)).unwrap();
            }
        }
    }
    if let Some(found) = &method.code {
        code(out, found);
    }
}

/// The class header, its attributes and its fields; the caller adds the methods.
pub(super) fn header(out: &mut String, class: &ClassFile) {
    let (signature, parent) = (
        optional(class.signature.as_deref()),
        optional(class.super_name.as_deref()),
    );
    let interfaces = list(&class.interfaces, |name| escaped(name));
    writeln!(
        out,
        "class {} {} {} {signature} {parent} {interfaces}",
        escaped(&class.name),
        class.version(),
        class.access
    )
    .unwrap();
    writeln!(
        out,
        "source {} {}",
        optional(class.source_file.as_deref()),
        optional(class.source_debug.as_deref())
    )
    .unwrap();
    let outer =
        [&class.outer_class, &class.outer_method, &class.outer_method_desc].map(|part| optional(part.as_deref()));
    writeln!(out, "outer {}", outer.join(" ")).unwrap();
    for inner in &class.inner_classes {
        let (outer, simple) = (
            optional(inner.outer_name.as_deref()),
            optional(inner.inner_name.as_deref()),
        );
        writeln!(out, "inner {} {outer} {simple} {}", escaped(&inner.name), inner.access).unwrap();
    }
    annotations(out, "", &class.visible_annotations, &class.invisible_annotations);
    for found in &class.fields {
        field(out, found);
    }
}

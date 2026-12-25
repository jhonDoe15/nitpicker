//! The record components, fields and methods of a class, in the order ASM visits them, and the instructions of a
//! method's body.
use super::{DEPRECATED, DEPRECATED_CLASS, Scan, describes};
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::class::{ACC_DEPRECATED, ACC_SYNTHETIC, Method};
use crate::java::bytecode::code::{Insn, Node, Operand, opcodes};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Handle};

const LAMBDA_FACTORY: &str = "java/lang/invoke/LambdaMetafactory";
const LAMBDA_PREFIX: &str = "lambda$";

fn inside(desc: &str) -> &str {
    desc.strip_prefix('L')
        .and_then(|rest| rest.strip_suffix(';'))
        .unwrap_or(desc)
}

fn human(method: &Method) -> String {
    let arguments: Vec<String> = descriptor::arguments(&method.desc).into_iter().map(describes).collect();
    format!("{}({})", method.name, arguments.join(","))
}

impl Scan<'_> {
    fn suppress_group(&mut self, desc: &str) {
        if self.matches_suppress(inside(desc)) {
            self.suppressed.insert(self.group);
        }
    }

    fn declaration(&mut self, kind: &str, member: &str, desc: Option<&str>) {
        if let Some(desc) = desc {
            let found = self.checker.descriptor(desc);
            self.report(found, format!("{kind} declaration of '{member}'"), -1, None);
        }
    }

    fn annotations(&mut self, listed: &[Annotation], skip_deprecated: bool, place: &str) {
        for desc in listed.iter().map(|annotation| annotation.desc.to_string()) {
            if skip_deprecated && desc == DEPRECATED {
                continue;
            }
            self.suppress_group(&desc);
            let found = self.checker.annotation(&desc);
            self.report(found, place.to_string(), -1, None);
        }
    }

    fn type_annotations(&mut self, listed: &[std::sync::Arc<str>], place: &str) {
        for desc in listed {
            let found = self.checker.annotation(desc);
            self.report(found, place.to_string(), -1, None);
        }
    }

    fn deprecation(&mut self, access: u32, place: &str) -> bool {
        let deprecated = access & ACC_DEPRECATED != 0;
        if deprecated {
            self.suppress_group(DEPRECATED);
            let found = self.checker.type_name(DEPRECATED_CLASS);
            self.report(found, place.to_string(), -1, None);
        }
        deprecated
    }

    pub(super) fn records(&mut self) {
        let extras = self.extras;
        for component in &extras.records {
            self.group += 1;
            if self.class_suppressed {
                continue;
            }
            let name = &component.name;
            self.declaration("record component", name, Some(&component.desc));
            for desc in &component.annotations {
                self.suppress_group(desc);
                let found = self.checker.annotation(desc);
                self.report(
                    found,
                    format!("annotation on record component declaration of '{name}'"),
                    -1,
                    None,
                );
            }
            self.type_annotations(
                &component.type_annotations,
                &format!("type annotation on record component declaration of '{name}'"),
            );
        }
    }

    pub(super) fn fields(&mut self) {
        let (class, extras) = (self.class, self.extras);
        for (at, field) in class.fields.iter().enumerate() {
            self.group += 1;
            if self.class_suppressed {
                continue;
            }
            let name = &field.name;
            self.declaration(
                "field",
                name,
                Some(&*field.desc).filter(|_| field.access & ACC_SYNTHETIC == 0),
            );
            let deprecated = self.deprecation(field.access, &format!("deprecation on field declaration of '{name}'"));
            self.annotations(
                &field.visible_annotations,
                deprecated,
                &format!("annotation on field declaration of '{name}'"),
            );
            self.annotations(
                &field.invisible_annotations,
                deprecated,
                &format!("annotation on field declaration of '{name}'"),
            );
            let place = format!("type annotation on field declaration of '{name}'");
            self.type_annotations(extras.fields.get(at).map_or(&[], Vec::as_slice), &place);
        }
    }

    fn reported(&mut self, method: &Method, place: &str, found: Option<String>, line: i32) {
        let target = Some((method.name.to_string(), method.desc.to_string()));
        self.report(found, format!("{place} of '{}'", human(method)), line, target);
    }

    fn method_annotations(&mut self, method: &Method, deprecated: bool) {
        let place = "annotation on method declaration";
        for desc in method
            .visible_annotations
            .iter()
            .chain(&method.invisible_annotations)
            .map(|annotation| annotation.desc.to_string())
        {
            if deprecated && desc == DEPRECATED {
                continue;
            }
            self.suppress_group(&desc);
            let found = self.checker.annotation(&desc);
            self.reported(method, place, found, -1);
        }
    }

    fn method_extras(&mut self, method: &Method, at: usize) {
        let extras = self.extras;
        for desc in extras.methods.get(at).into_iter().flatten() {
            let found = self.checker.annotation(desc);
            self.reported(method, "type annotation on method declaration", found, -1);
        }
        let parameters = method
            .visible_parameter_annotations
            .iter()
            .chain(&method.invisible_parameter_annotations);
        for desc in parameters.flatten().map(|annotation| annotation.desc.to_string()) {
            let found = self.checker.annotation(&desc);
            self.reported(method, "parameter annotation on method declaration", found, -1);
        }
    }

    pub(super) fn methods(&mut self) {
        let class = self.class;
        for (at, method) in class.methods.iter().enumerate() {
            self.group += 1;
            if self.class_suppressed {
                continue;
            }
            if method.access & ACC_SYNTHETIC == 0 {
                let found = self.checker.descriptor(&method.desc);
                self.reported(method, "method declaration", found, -1);
            }
            let deprecated = method.access & ACC_DEPRECATED != 0;
            if deprecated {
                self.suppress_group(DEPRECATED);
                let found = self.checker.type_name(DEPRECATED_CLASS);
                self.reported(method, "deprecation on method declaration", found, -1);
            }
            self.method_annotations(method, deprecated);
            self.method_extras(method, at);
            self.body(method);
        }
    }

    fn body(&mut self, method: &Method) {
        let Some(code) = &method.code else { return };
        let mut line = -1;
        for node in &code.nodes {
            match node {
                Node::Line { line: number, .. } => line = i32::from(*number),
                Node::Insn(insn) => {
                    for found in self.instruction(insn) {
                        self.reported(method, "method body", Some(found), line);
                    }
                }
                _ => {}
            }
        }
    }

    fn handle(&mut self, handle: &Handle, lambda_factory: bool) -> Option<String> {
        let member = &handle.member;
        match handle.tag {
            1..=4 => self.checker.field_access(&member.owner, &member.name),
            5..=9 => {
                if lambda_factory && member.owner == self.class.name && member.name.starts_with(LAMBDA_PREFIX) {
                    self.lambdas
                        .insert((member.name.to_string(), member.desc.to_string()), self.group);
                }
                let virtual_call = handle.tag == 5 || handle.tag == 9;
                self.checker
                    .method_access(&member.owner, &member.name, &member.desc, virtual_call)
            }
            _ => None,
        }
    }

    fn constant(&mut self, constant: &Const, lambda_factory: bool) -> Option<String> {
        match constant {
            Const::Class(name) => self.checker.type_name(name),
            Const::MethodType(desc) => self.checker.descriptor(desc),
            Const::Handle(handle) => self.handle(handle, lambda_factory),
            _ => None,
        }
    }

    fn instruction(&mut self, insn: &Insn) -> Vec<String> {
        let found = match (&insn.operand, insn.opcode) {
            (Operand::Method(member), _) => {
                let virtual_call = insn.opcode == opcodes::INVOKEVIRTUAL || insn.opcode == opcodes::INVOKEINTERFACE;
                self.checker
                    .method_access(&member.owner, &member.name, &member.desc, virtual_call)
            }
            (Operand::Field(member), _) => self.checker.field_access(&member.owner, &member.name),
            (Operand::Type(name), opcodes::ANEWARRAY) => self.checker.type_name(name),
            (Operand::MultiNewArray { desc, .. }, _) => self.checker.descriptor(desc),
            (Operand::Ldc(constant), _) => self.constant(constant, false),
            (Operand::Dynamic(call), _) => {
                let factory = *call.bootstrap.member.owner == *LAMBDA_FACTORY;
                let mut found = vec![self.handle(&call.bootstrap, false)];
                found.extend(call.arguments.iter().map(|argument| self.constant(argument, factory)));
                return found.into_iter().flatten().collect();
            }
            _ => None,
        };
        found.into_iter().collect()
    }
}

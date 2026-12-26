use super::codeless::declares_nothing;
use super::text::{class_names, declaring};
use super::{Kind, Member, Reference, Role, SourceSet, Summary, Symbol, Type, extension, files, has_class, source_of};
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ClassFile, Field, Method, Options};
use crate::java::bytecode::code::{Operand, opcodes};
use crate::java::bytecode::extras::{self, Extras};
use crate::java::bytecode::pool::{Const, Handle};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ACC_BRIDGE: u32 = 0x0040;
const LAMBDA_FACTORY: &str = "java/lang/invoke/LambdaMetafactory";

impl Summary {
    pub(super) fn set(&mut self, set: &SourceSet) {
        let roots: Vec<PathBuf> = set.sources.iter().chain(&set.generated).cloned().collect();
        let mut compiled = HashSet::new();
        let mut file_names = HashSet::new();
        for folder in &set.classes {
            let kept: Arc<Path> = folder.as_path().into();
            for file in files(folder, &mut self.problems)
                .into_iter()
                .filter(|file| extension(file) == "class")
            {
                let options = Options {
                    skip_frames: true,
                    ..Options::default()
                };
                let read = std::fs::read(&file)
                    .ok()
                    .and_then(|bytes| Some((ClassFile::read(&bytes, options).ok()?, extras::read(&bytes).ok()?)));
                let Some((class, extras)) = read else {
                    self.problems.push(format!("unreadable class {}", file.display()));
                    continue;
                };
                let source = source_of(&class, &roots);
                compiled.extend(source.clone());
                file_names.extend(class.source_file.clone());
                self.class(&class, &extras, set, (&kept, source));
            }
        }
        for root in &roots {
            for source in files(root, &mut self.problems) {
                if !has_class(&source, &compiled, &file_names) && !declares_nothing(&source) {
                    self.problems.push(format!("no class of {}", source.display()));
                }
                self.source(&source);
            }
        }
    }

    fn in_build(type_name: &str) -> bool {
        !type_name.starts_with("java/") && !type_name.starts_with("jdk/")
    }

    fn refer(&mut self, owner: &str, member: Option<&str>, from: Symbol, kind: Kind) {
        if !Self::in_build(owner) {
            return;
        }
        let target = match member {
            Some(member) => self.names.intern(&format!("{owner}#{member}")),
            None => self.names.intern(owner),
        };
        self.references.push(Reference { target, from, kind });
    }

    fn type_name(&mut self, name: &str, from: Symbol, kind: Kind) {
        if name.starts_with('[') {
            self.types_in(name, from, kind);
        } else {
            self.refer(name, None, from, kind);
        }
    }

    fn types_in(&mut self, text: &str, from: Symbol, kind: Kind) {
        for name in class_names(text) {
            self.refer(&name, None, from, kind);
        }
    }

    fn annotations(&mut self, lists: [&[Annotation]; 2], from: Symbol) -> Vec<Symbol> {
        let mut found = Vec::new();
        for annotation in lists.into_iter().flatten() {
            found.push(self.annotation(annotation, from));
        }
        found
    }

    fn annotation(&mut self, annotation: &Annotation, from: Symbol) -> Symbol {
        self.types_in(&annotation.desc, from, Kind::Type);
        for (name, value) in &annotation.values {
            if let Some(owner) = class_names(&annotation.desc).first() {
                self.refer(owner, Some(&format!("{name}()")), from, Kind::Call);
            }
            self.element(value, from);
        }
        self.names.intern(
            class_names(&annotation.desc)
                .first()
                .map_or(&annotation.desc, String::as_str),
        )
    }

    fn element(&mut self, value: &Element, from: Symbol) {
        match value {
            Element::Text(text) => self.code_string(text),
            Element::Class(desc) => self.types_in(desc, from, Kind::Literal),
            Element::Enum(desc, constant) => {
                if let Some(owner) = class_names(desc).first() {
                    self.refer(owner, Some(&format!("{constant}:{desc}")), from, Kind::Read);
                }
            }
            Element::Annotation(annotation) => {
                self.annotation(annotation, from);
            }
            Element::Array(values) => values.iter().for_each(|value| self.element(value, from)),
            _ => {}
        }
    }

    fn type_annotations(&mut self, lists: &[std::sync::Arc<str>], from: Symbol) {
        for descriptor in lists {
            self.types_in(descriptor, from, Kind::Type);
        }
    }

    fn class(
        &mut self,
        class: &ClassFile,
        extras: &Extras,
        set: &SourceSet,
        (folder, source): (&Arc<Path>, Option<PathBuf>),
    ) {
        let owner: &str = &class.name;
        if owner == "module-info" || owner.ends_with("package-info") {
            return;
        }
        let name = self.names.intern(owner);
        self.bound_class(class, name);
        let is_generated = |source: &PathBuf| set.generated.iter().any(|root| source.starts_with(root));
        let role = if source.as_ref().is_some_and(is_generated) {
            Role::Generated
        } else {
            set.role
        };
        let nested = class.inner_classes.iter().find(|inner| *inner.name == *owner);
        let access = nested.map_or(class.access, |inner| u32::from(inner.access) | (class.access & !0x0007));
        let enclosing = nested
            .and_then(|inner| inner.outer_name.as_ref())
            .or(class.outer_class.as_ref());
        let enclosing = enclosing.map(|outer| self.names.intern(outer));
        let supertypes = self.supertypes(class, name);
        let annotations = self.annotations([&class.visible_annotations, &class.invisible_annotations], name);
        self.type_annotations(&extras.class, name);
        for component in &extras.records {
            self.type_annotations(&component.type_annotations, name);
        }
        let (members, bridges) = self.members(class, extras, name);
        self.types.push(Type {
            name,
            access,
            role,
            source,
            folder: folder.clone(),
            supertypes,
            annotations,
            members,
            bridges,
            enclosing,
        });
    }

    fn supertypes(&mut self, class: &ClassFile, name: Symbol) -> Vec<Symbol> {
        let written = || class.super_name.iter().chain(&class.interfaces);
        let supertypes = written().map(|name| self.names.intern(name)).collect();
        for supertype in written() {
            self.refer(supertype, None, name, Kind::Type);
        }
        if let Some(signature) = &class.signature {
            self.types_in(signature, name, Kind::Type);
        }
        supertypes
    }

    fn members(&mut self, class: &ClassFile, extras: &Extras, name: Symbol) -> (Vec<Member>, Vec<(Symbol, Symbol)>) {
        let (mut members, mut bridges) = (Vec::new(), Vec::new());
        for (at, field) in class.fields.iter().enumerate() {
            members.push(self.field(&class.name, field));
            self.type_annotations(extras.fields.get(at).map_or(&[][..], Vec::as_slice), name);
        }
        for (at, method) in class.methods.iter().enumerate() {
            self.type_annotations(extras.methods.get(at).map_or(&[][..], Vec::as_slice), name);
            if method.access & ACC_BRIDGE == 0 {
                members.push(self.method(&class.name, method));
            } else {
                bridges.extend(self.bridge(&class.name, method));
            }
        }
        (members, bridges)
    }

    fn field(&mut self, owner: &str, field: &Field) -> Member {
        let from = self.names.intern(&format!("{owner}#{}", field.name));
        let name = self.names.intern(&format!("{owner}#{}:{}", field.name, field.desc));
        self.types_in(field.signature.as_deref().unwrap_or(&field.desc), from, Kind::Type);
        if let Some(Const::Text(text)) = &field.value {
            self.code_string(text);
        }
        let annotations = self.annotations([&field.visible_annotations, &field.invisible_annotations], from);
        Member {
            name,
            access: field.access,
            annotations,
            constant: field.value.is_some(),
        }
    }

    fn bridge(&mut self, owner: &str, method: &Method) -> Option<(Symbol, Symbol)> {
        let nodes = &method.code.as_ref()?.nodes;
        let target = nodes
            .iter()
            .filter_map(|node| node.insn())
            .find_map(|insn| match &insn.operand {
                Operand::Method(member) if member.name == method.name => Some(member.clone()),
                _ => None,
            })?;
        let bridge = self.names.intern(&format!("{owner}#{}{}", method.name, method.desc));
        let target = self
            .names
            .intern(&format!("{}#{}{}", target.owner, target.name, target.desc));
        Some((bridge, target))
    }

    fn method(&mut self, owner: &str, method: &Method) -> Member {
        let from = self.names.intern(&format!("{owner}#{}", declaring(&method.name)));
        let name = self.names.intern(&format!("{owner}#{}{}", method.name, method.desc));
        let lists = [&method.visible_annotations[..], &method.invisible_annotations[..]];
        let annotations = self.annotations(lists, from);
        self.bound_bean(method);
        let parameters = method
            .visible_parameter_annotations
            .iter()
            .chain(&method.invisible_parameter_annotations);
        for annotation in parameters.flatten() {
            self.annotation(annotation, from);
        }
        if let Some(default) = &method.annotation_default {
            self.element(default, from);
        }
        self.types_in(method.signature.as_deref().unwrap_or(&method.desc), from, Kind::Type);
        for thrown in &method.exceptions {
            self.refer(thrown, None, from, Kind::Type);
        }
        self.describing(matches!(&*method.name, "equals" | "hashCode" | "toString"));
        if let Some(code) = &method.code {
            for node in &code.nodes {
                let Some(insn) = node.insn() else { continue };
                self.instruction(insn.opcode, &insn.operand, from);
            }
            for handler in code.try_catch.iter().filter_map(|handler| handler.kind.as_ref()) {
                self.refer(handler, None, from, Kind::Type);
            }
        }
        self.describing(false);
        Member {
            name,
            access: method.access,
            annotations,
            constant: false,
        }
    }

    fn instruction(&mut self, opcode: u8, operand: &Operand, from: Symbol) {
        match operand {
            Operand::Method(member) => {
                self.type_name(&member.owner, from, Kind::Type);
                self.refer(
                    &member.owner,
                    Some(&format!("{}{}", member.name, member.desc)),
                    from,
                    Kind::Call,
                );
            }
            Operand::Field(member) => {
                let written = opcode == opcodes::PUTFIELD || opcode == opcodes::PUTSTATIC;
                let kind = if written { Kind::Write } else { Kind::Read };
                self.type_name(&member.owner, from, Kind::Type);
                self.refer(
                    &member.owner,
                    Some(&format!("{}:{}", member.name, member.desc)),
                    from,
                    kind,
                );
            }
            Operand::Type(name) => {
                let kind = if opcode == opcodes::NEW {
                    Kind::Instantiate
                } else {
                    Kind::Type
                };
                self.type_name(name, from, kind);
            }
            Operand::MultiNewArray { desc, .. } => self.types_in(desc, from, Kind::Type),
            Operand::Ldc(constant) => self.constant(constant, from),
            Operand::Dynamic(call) => {
                if *call.bootstrap.member.owner == *LAMBDA_FACTORY
                    && let Some((_, returned)) = call.desc.split_once(')')
                {
                    self.types_in(returned, from, Kind::Lambda);
                }
                self.types_in(&call.desc, from, Kind::Type);
                call.arguments.iter().for_each(|argument| self.constant(argument, from));
            }
            _ => {}
        }
    }

    fn constant(&mut self, constant: &Const, from: Symbol) {
        match constant {
            Const::Text(text) => self.code_string(text),
            Const::Class(name) => self.type_name(name, from, Kind::Literal),
            Const::MethodType(desc) => self.types_in(desc, from, Kind::Type),
            Const::Handle(handle) => self.handle(handle, from),
            Const::Dynamic(dynamic) => dynamic
                .arguments
                .iter()
                .for_each(|argument| self.constant(argument, from)),
            _ => {}
        }
    }

    fn handle(&mut self, handle: &Handle, from: Symbol) {
        let member = &handle.member;
        let (signature, kind) = match handle.tag {
            1 | 2 => (format!("{}:{}", member.name, member.desc), Kind::Read),
            3 | 4 => (format!("{}:{}", member.name, member.desc), Kind::Write),
            _ => (format!("{}{}", member.name, member.desc), Kind::Call),
        };
        if handle.tag == 8 {
            self.refer(&member.owner, None, from, Kind::Lambda);
        }
        self.refer(&member.owner, Some(&signature), from, kind);
    }
}

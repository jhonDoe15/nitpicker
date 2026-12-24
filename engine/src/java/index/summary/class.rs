use super::text::{class_names, declaring};
use super::{Kind, Member, Reference, SourceSet, Summary, Symbol, Type, extension, files, has_class, source_of};
use super::Role;
use crate::java::bytecode::annotations::{Annotation, Element};
use crate::java::bytecode::class::{ClassFile, Field, Method, Options};
use crate::java::bytecode::code::{Operand, opcodes};
use crate::java::bytecode::pool::{Const, Handle};
use std::collections::HashSet;
use std::path::PathBuf;

const ACC_BRIDGE: u32 = 0x0040;
const LAMBDA_FACTORY: &str = "java/lang/invoke/LambdaMetafactory";

pub(super) struct Reader<'a> {
    pub(super) summary: Summary,
    pub(super) libraries: &'a HashSet<String>,
}

impl Reader<'_> {
    pub(super) fn set(&mut self, set: &SourceSet) {
        let roots: Vec<PathBuf> = set.sources.iter().chain(&set.generated).cloned().collect();
        let mut compiled = HashSet::new();
        let mut file_names = HashSet::new();
        for file in set.classes.iter().flat_map(|folder| files(folder)).filter(|file| extension(file) == "class") {
            let options = Options { skip_frames: true, ..Options::default() };
            let read = std::fs::read(&file).ok().and_then(|bytes| ClassFile::read(&bytes, options).ok());
            let Some(class) = read else {
                self.summary.problems.push(format!("unreadable class {}", file.display()));
                continue;
            };
            let source = source_of(&class, &roots);
            compiled.extend(source.clone());
            file_names.extend(class.source_file.clone());
            self.class(&class, set, source);
        }
        for source in set.sources.iter().flat_map(|root| files(root)) {
            if !has_class(&source, &compiled, &file_names) {
                self.summary.problems.push(format!("no class of {}", source.display()));
            }
        }
    }

    fn in_build(&self, type_name: &str) -> bool {
        !type_name.starts_with("java/") && !type_name.starts_with("jdk/") && !self.libraries.contains(type_name)
    }

    fn refer(&mut self, owner: &str, member: Option<&str>, from: Symbol, kind: Kind) {
        if !self.in_build(owner) {
            return;
        }
        let target = match member {
            Some(member) => self.summary.names.intern(&format!("{owner}#{member}")),
            None => self.summary.names.intern(owner),
        };
        self.summary.references.push(Reference { target, from, kind });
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
            self.refer(name, None, from, kind);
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
        for (_, value) in &annotation.values {
            self.element(value, from);
        }
        self.summary.names.intern(class_names(&annotation.desc).first().copied().unwrap_or(&annotation.desc))
    }

    fn element(&mut self, value: &Element, from: Symbol) {
        match value {
            Element::Text(text) => self.summary.string(text),
            Element::Class(desc) => self.types_in(desc, from, Kind::Literal),
            Element::Enum(desc, constant) => {
                if let Some(owner) = class_names(desc).first() {
                    let owner = owner.to_string();
                    self.refer(&owner, Some(&format!("{constant}:{desc}")), from, Kind::Read);
                }
            }
            Element::Annotation(annotation) => {
                self.annotation(annotation, from);
            }
            Element::Array(values) => values.iter().for_each(|value| self.element(value, from)),
            _ => {}
        }
    }

    fn class(&mut self, class: &ClassFile, set: &SourceSet, source: Option<PathBuf>) {
        let owner: &str = &class.name;
        if owner == "module-info" || owner.ends_with("package-info") {
            return;
        }
        let name = self.summary.names.intern(owner);
        let generated = source.as_ref().is_some_and(|source| set.generated.iter().any(|root| source.starts_with(root)));
        let role = if generated { Role::Generated } else { set.role };
        let nested = class.inner_classes.iter().find(|inner| *inner.name == *owner);
        let access = nested.map_or(class.access, |inner| u32::from(inner.access) | (class.access & !0x0007));
        let enclosing = nested.and_then(|inner| inner.outer_name.as_ref()).or(class.outer_class.as_ref());
        let enclosing = enclosing.map(|outer| self.summary.names.intern(outer));
        let supertypes = class.super_name.iter().chain(&class.interfaces).map(|name| self.summary.names.intern(name)).collect();
        for supertype in class.super_name.iter().chain(&class.interfaces) {
            self.refer(supertype, None, name, Kind::Type);
        }
        if let Some(signature) = &class.signature {
            self.types_in(signature, name, Kind::Type);
        }
        let annotations = self.annotations([&class.visible_annotations, &class.invisible_annotations], name);
        let mut members = Vec::new();
        for field in &class.fields {
            members.push(self.field(owner, field));
        }
        for method in &class.methods {
            members.push(self.method(owner, method));
        }
        self.summary.types.push(Type { name, access, role, source, supertypes, annotations, members, enclosing });
    }

    fn field(&mut self, owner: &str, field: &Field) -> Member {
        let from = self.summary.names.intern(&format!("{owner}#{}", field.name));
        let name = self.summary.names.intern(&format!("{owner}#{}:{}", field.name, field.desc));
        self.types_in(field.signature.as_deref().unwrap_or(&field.desc), from, Kind::Type);
        if let Some(Const::Text(text)) = &field.value {
            self.summary.string(text);
        }
        let annotations = self.annotations([&field.visible_annotations, &field.invisible_annotations], from);
        Member { name, access: field.access, annotations, constant: field.value.is_some() }
    }

    fn method(&mut self, owner: &str, method: &Method) -> Member {
        let from = self.summary.names.intern(&format!("{owner}#{}", declaring(&method.name)));
        let name = self.summary.names.intern(&format!("{owner}#{}{}", method.name, method.desc));
        let lists = [&method.visible_annotations[..], &method.invisible_annotations[..]];
        let annotations = self.annotations(lists, from);
        let parameters = method.visible_parameter_annotations.iter().chain(&method.invisible_parameter_annotations);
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
        if method.access & ACC_BRIDGE == 0
            && let Some(code) = &method.code
        {
            for node in &code.nodes {
                let Some(insn) = node.insn() else { continue };
                self.instruction(insn.opcode, &insn.operand, from);
            }
            for handler in code.try_catch.iter().filter_map(|handler| handler.kind.as_ref()) {
                self.refer(handler, None, from, Kind::Type);
            }
        }
        Member { name, access: method.access, annotations, constant: false }
    }

    fn instruction(&mut self, opcode: u8, operand: &Operand, from: Symbol) {
        match operand {
            Operand::Method(member) => {
                self.type_name(&member.owner, from, Kind::Type);
                self.refer(&member.owner, Some(&format!("{}{}", member.name, member.desc)), from, Kind::Call);
            }
            Operand::Field(member) => {
                let written = opcode == opcodes::PUTFIELD || opcode == opcodes::PUTSTATIC;
                let kind = if written { Kind::Write } else { Kind::Read };
                self.type_name(&member.owner, from, Kind::Type);
                self.refer(&member.owner, Some(&format!("{}:{}", member.name, member.desc)), from, kind);
            }
            Operand::Type(name) => {
                let kind = if opcode == opcodes::NEW { Kind::Instantiate } else { Kind::Type };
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
            Const::Text(text) => self.summary.string(text),
            Const::Class(name) => self.type_name(name, from, Kind::Literal),
            Const::MethodType(desc) => self.types_in(desc, from, Kind::Type),
            Const::Handle(handle) => self.handle(handle, from),
            Const::Dynamic(dynamic) => dynamic.arguments.iter().for_each(|argument| self.constant(argument, from)),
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
            self.refer(&member.owner, None, from, Kind::Instantiate);
        }
        self.refer(&member.owner, Some(&signature), from, kind);
    }
}


use super::Parser;
use crate::java::formatter::syntax::{
    Child, Constant, Directive, Method, Modifiers, Node, NodeKind, TypeDeclaration, TypeKind,
};

const TYPE_WORDS: [(&str, TypeKind); 3] = [
    ("class", TypeKind::Class),
    ("interface", TypeKind::Interface),
    ("enum", TypeKind::Enum),
];

fn has_sealing(words: &[&str]) -> bool {
    words.iter().any(|word| matches!(*word, "sealed" | "non-sealed"))
}

impl<'t> Parser<'_, 't> {
    pub fn file(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let package = self.attempt(|parser| {
            let annotations = parser.annotations()?;
            parser.expect("package")?;
            let name = parser.qualified()?;
            parser.expect(";")?;
            Some(parser.child(start, NodeKind::Package(annotations, name)))
        });
        let (mut imports, mut members) = (Vec::new(), Vec::new());
        let mut module = None;
        while !self.input.text[self.start()..].is_empty() {
            let start = self.start();
            if self.takes(";") {
                members.push(self.node(start, NodeKind::Empty));
            } else if self.is("import") && members.is_empty() {
                imports.push(self.import()?);
            } else if let Some(declared) = self.attempt(Self::module) {
                module = Some(declared);
            } else {
                self.member("", None, &mut members)?;
            }
        }
        let is_implicit = !members
            .iter()
            .all(|member| matches!(member.kind, NodeKind::Empty | NodeKind::Type(_)));
        if is_implicit {
            members.retain(|member| !matches!(member.kind, NodeKind::Empty));
            let modifiers = Modifiers {
                annotations: Vec::new(),
            };
            let mut implicit = TypeDeclaration::new(TypeKind::Implicit, modifiers, "");
            implicit.members = members;
            members = vec![self.node(start, NodeKind::Type(implicit))];
        }
        Some(self.node(
            start,
            NodeKind::File {
                package,
                imports,
                types: members,
                module,
            },
        ))
    }

    fn import(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        self.expect("import")?;
        self.takes("static");
        if self.is("module") {
            return None;
        }
        let name = self.qualified()?;
        self.expect(";")?;
        Some(self.node(start, NodeKind::Import(name)))
    }

    fn module(&mut self) -> Option<Child<'t>> {
        let start = self.start();
        let annotations = self.annotations()?;
        self.takes("open");
        self.expect("module")?;
        let name = self.qualified()?;
        self.expect("{")?;
        let mut directives = Vec::new();
        while !self.takes("}") {
            directives.push(self.directive()?);
        }
        Some(self.child(
            start,
            NodeKind::Module {
                annotations,
                name,
                directives,
            },
        ))
    }

    fn directive(&mut self) -> Option<Directive<'t>> {
        let word = self.name()?;
        let separator = match word {
            "exports" | "opens" => "to",
            "provides" => "with",
            "uses" | "requires" => "",
            _ => return None,
        };
        let mut modifiers = Vec::new();
        while word == "requires" && !self.is_at(self.at + 1, ";") && !self.is_at(self.at + 1, ".") {
            let modifier = self.any_word();
            (matches!(modifier, "static" | "transitive") && !modifiers.contains(&modifier)).then_some(())?;
            modifiers.push(modifier);
        }
        if word == "requires" && self.is("transitive") {
            return None;
        }
        let name = self.qualified()?;
        let mut items = Vec::new();
        if !separator.is_empty() && self.takes(separator) {
            items = self.separated(",", |parser| parser.qualified().map(|name| *name))?;
        }
        if word == "provides" && items.is_empty() {
            return None;
        }
        self.expect(";")?;
        Some(Directive {
            word,
            name,
            separator,
            items,
        })
    }

    pub fn is_type_declaration(&self) -> bool {
        let is_record =
            self.is("record") && self.is_name_at(self.at + 1) && { matches!(self.text_at(self.at + 2), "(" | "<") };
        is_record || self.is("@") || TYPE_WORDS.iter().any(|(word, _)| self.is(word))
    }

    pub fn type_declaration(&mut self, start: usize, modifiers: Modifiers<'t>) -> Option<Node<'t>> {
        self.deeper(|parser| {
            let kind = if parser.takes("record") {
                TypeKind::Record
            } else if parser.takes("@") {
                parser.expect("interface")?;
                TypeKind::Annotation
            } else {
                TYPE_WORDS.iter().find(|(word, _)| parser.takes(word))?.1
            };
            let is_sealable = matches!(kind, TypeKind::Class | TypeKind::Interface);
            if !is_sealable && has_sealing(&parser.modifier_words) {
                return None;
            }
            let is_sealed = parser.modifier_words.contains(&"sealed");
            let name = parser.name()?;
            let mut declared = TypeDeclaration::new(kind, modifiers, name);
            declared.parameters = parser.type_parameters()?;
            if kind == TypeKind::Record {
                declared.components = parser.components()?;
            }
            if kind == TypeKind::Interface {
                declared.interfaces = parser.types_behind("extends")?;
            } else if parser.takes("extends") {
                declared.superclass = Some(parser.any_type()?);
            }
            if kind != TypeKind::Interface {
                declared.interfaces = parser.types_behind("implements")?;
            }
            declared.permits = parser.types_behind("permits")?;
            if !declared.permits.is_empty() && !is_sealed {
                return None;
            }
            parser.expect("{")?;
            if kind == TypeKind::Enum {
                declared.constants = parser.constants()?;
            }
            declared.members = parser.members(name, Some(kind))?;
            Some(parser.node(start, NodeKind::Type(declared)))
        })
    }

    fn constants(&mut self) -> Option<Vec<Constant<'t>>> {
        let mut constants = Vec::new();
        while !matches!(self.text(), ";" | "}") {
            if constants.is_empty() && self.takes(",") {
                break;
            }
            let start = self.start();
            let annotations = self.annotations()?;
            let name = self.name()?;
            let arguments = if self.is("(") { self.arguments()? } else { Vec::new() };
            let body = if self.is("{") { Some(self.class_body()?) } else { None };
            constants.push(Constant {
                start,
                annotations,
                name,
                arguments,
                body,
            });
            if !self.takes(",") {
                break;
            }
        }
        (self.takes(";") || self.is("}")).then_some(constants)
    }

    pub fn class_body(&mut self) -> Option<Vec<Node<'t>>> {
        self.expect("{")?;
        self.deeper(|parser| parser.members("", None))
    }

    fn members(&mut self, class: &str, kind: Option<TypeKind>) -> Option<Vec<Node<'t>>> {
        let mut members = Vec::new();
        while !self.takes("}") {
            if !self.takes(";") {
                self.member(class, kind, &mut members)?;
            }
        }
        Some(members)
    }

    fn member(&mut self, class: &str, kind: Option<TypeKind>, members: &mut Vec<Node<'t>>) -> Option<()> {
        let start = self.start();
        if self.is("{") || self.is("static") && self.is_at(self.at + 1, "{") {
            let is_static = self.takes("static");
            let has_block = match kind {
                Some(TypeKind::Record) => is_static,
                Some(TypeKind::Interface | TypeKind::Annotation) => false,
                _ => true,
            };
            has_block.then_some(())?;
            let statements = self.statements_in_braces()?;
            members.push(self.node(start, NodeKind::Block { is_static, statements }));
            return Some(());
        }
        let mut modifiers = self.modifiers()?;
        if self.is_type_declaration() {
            members.push(self.type_declaration(start, modifiers)?);
            return Some(());
        }
        if has_sealing(&self.modifier_words) {
            return None;
        }
        let is_field_of_record = kind == Some(TypeKind::Record) && !self.modifier_words.contains(&"static");
        let type_parameters = self.type_parameters()?;
        modifiers.annotations.extend(self.annotations()?);
        if self.is_name() && matches!(self.text_at(self.at + 1), "(" | "{") {
            let is_compact = self.is_at(self.at + 1, "{") && self.is(class);
            (is_compact || self.is_at(self.at + 1, "(")).then_some(())?;
            members.push(self.method(start, Method::new(modifiers, type_parameters, None, is_compact))?);
            return Some(());
        }
        let type_start = self.start();
        let of_type = self.plain_type()?;
        if self.is_at(self.at + 1, "(") {
            let method = Method::new(modifiers, type_parameters, Some(of_type), false);
            members.push(self.method_of(start, type_start, method)?);
            return Some(());
        }
        if is_field_of_record {
            return None;
        }
        members.extend(self.variables(start, modifiers, of_type)?);
        self.expect(";")
    }
}

impl<'t> TypeDeclaration<'t> {
    fn new(kind: TypeKind, modifiers: Modifiers<'t>, name: &'t str) -> Self {
        TypeDeclaration {
            kind,
            modifiers,
            name,
            parameters: Vec::new(),
            components: Vec::new(),
            superclass: None,
            interfaces: Vec::new(),
            permits: Vec::new(),
            constants: Vec::new(),
            members: Vec::new(),
        }
    }
}

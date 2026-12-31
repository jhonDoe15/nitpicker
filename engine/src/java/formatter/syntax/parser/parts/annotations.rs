use crate::java::formatter::input::Kind;
use crate::java::formatter::syntax::parser::MODIFIERS;
use crate::java::formatter::syntax::parser::Parser;
use crate::java::formatter::syntax::{Modifiers, Node, NodeKind};

impl<'t> Parser<'_, 't> {
    pub fn is_annotation(&self) -> bool {
        self.is("@") && !self.is_at(self.at + 1, "interface")
    }

    pub fn annotations(&mut self) -> Option<Vec<Node<'t>>> {
        let mut annotations = Vec::new();
        while self.is_annotation() {
            annotations.push(self.annotation()?);
        }
        Some(annotations)
    }

    pub fn annotation(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        self.expect("@")?;
        let name = self.qualified()?;
        let mut arguments = Vec::new();
        if self.takes("(") {
            if !self.is(")") {
                arguments = self.separated(",", Self::annotation_argument)?;
            }
            self.expect(")")?;
        }
        Some(self.node(start, NodeKind::Annotation(name, arguments)))
    }

    pub fn annotation_argument(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        if !(self.is_name() && self.is_at(self.at + 1, "=") && !self.is_at(self.at + 1, "==")) {
            return self.annotation_value();
        }
        let name = self.name()?;
        let name = self.child(start, NodeKind::Identifier(name));
        self.expect("=")?;
        let value = Box::new(self.annotation_value()?);
        Some(self.node(start, NodeKind::Assign("=", name, value)))
    }

    pub fn annotation_value(&mut self) -> Option<Node<'t>> {
        match self.text() {
            "@" => self.deeper(Self::annotation),
            "{" => self.deeper(|parser| parser.values(Self::annotation_value)),
            _ => self.ternary(),
        }
    }

    /// `{ a, b, }` as an array without a type.
    pub fn values(&mut self, read: impl Fn(&mut Self) -> Option<Node<'t>>) -> Option<Node<'t>> {
        let start = self.start();
        self.expect("{")?;
        let mut values = Vec::new();
        while !self.is("}") {
            if values.is_empty() && self.takes(",") {
                break;
            }
            values.push(read(self)?);
            if !self.takes(",") {
                break;
            }
        }
        self.expect("}")?;
        let (annotations, sizes) = (Vec::new(), Vec::new());
        Some(self.node(
            start,
            NodeKind::NewArray {
                of_type: None,
                annotations,
                sizes,
                values: Some(values),
            },
        ))
    }

    pub fn is_modifier(&self) -> bool {
        let next_is_name = self.is_name_at(self.at + 1) || self.kind_at(self.at + 1) == Kind::Word;
        match self.text() {
            "sealed" => next_is_name || self.is_at(self.at + 1, "@"),
            "default" => !(self.is_at(self.at + 1, ":") || self.is_at(self.at + 1, "->")),
            text => MODIFIERS.contains(&text),
        }
    }

    /// The modifiers of a variable that is no field.
    pub fn local_modifiers(&mut self) -> Option<Modifiers<'t>> {
        let modifiers = self.modifiers()?;
        let is_local = self.modifier_words.iter().all(|word| *word == "final");
        is_local.then_some(modifiers)
    }

    pub fn modifiers(&mut self) -> Option<Modifiers<'t>> {
        let mut modifiers = Modifiers {
            start: self.start(),
            annotations: Vec::new(),
        };
        let mut words = Vec::new();
        loop {
            if self.is_annotation() {
                modifiers.annotations.push(self.annotation()?);
            } else if self.is("non") && self.is_at(self.at + 1, "-") && self.is_at(self.at + 2, "sealed") {
                self.at += 3;
                words.push("non-sealed");
            } else if self.is_modifier() {
                let word = self.any_word();
                (!words.contains(&word)).then_some(())?;
                words.push(word);
            } else {
                self.modifier_words = words;
                return Some(modifiers);
            }
        }
    }
}

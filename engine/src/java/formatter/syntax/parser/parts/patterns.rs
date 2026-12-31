use crate::java::formatter::input::Kind;
use crate::java::formatter::syntax::parser::Parser;
use crate::java::formatter::syntax::{Node, NodeKind, Variable};

impl<'t> Parser<'_, 't> {
    /// The type or pattern behind `instanceof`.
    pub fn tested(&mut self) -> Option<Node<'t>> {
        self.attempt(Self::pattern)
            .or_else(|| self.any_type().map(|node| *node))
    }

    pub fn pattern(&mut self) -> Option<Node<'t>> {
        self.deeper(|parser| {
            let start = parser.start();
            if parser.is("_") && matches!(parser.text_at(parser.at + 1), "," | ")" | "->" | ":" | "-") {
                parser.at += 1;
                return Some(parser.node(start, NodeKind::AnyPattern));
            }
            let modifiers = parser.local_modifiers()?;
            let is_var = parser.is("var") && parser.is_name_at(parser.at + 1);
            let of_type = parser.plain_type()?;
            if parser.takes("(") {
                let mut nested = Vec::new();
                if !parser.is(")") {
                    nested = parser.separated(",", Self::pattern)?;
                }
                parser.expect(")")?;
                return Some(parser.node(start, NodeKind::RecordPattern(of_type, nested)));
            }
            if parser.is("when") && parser.kind_at(parser.at + 1) != Kind::Sign {
                return None;
            }
            let name = parser.variable_name()?;
            let of_type = (!is_var).then_some(of_type);
            let variable = Variable {
                modifiers,
                of_type,
                name,
                receiver: None,
                value: None,
            };
            Some(parser.node(start, NodeKind::Binding(variable)))
        })
    }

    /// The name of a variable; empty for `_`.
    pub fn variable_name(&mut self) -> Option<&'t str> {
        if self.takes("_") { Some("") } else { self.name() }
    }

    pub fn cast(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let closing = self.closing();
        self.expect("(")?;
        let is_primitive = self.is_primitive();
        let mut types = self.separated("&", |parser| parser.any_type().map(|node| *node))?;
        if self.at != closing {
            return None;
        }
        self.expect(")")?;
        let is_plain_primitive = is_primitive && matches!(types[0].kind, NodeKind::Primitive(_));
        if !is_plain_primitive && !self.is_operand_start() {
            return None;
        }
        let first = types[0].start;
        let end = types.last()?.end;
        let of_type = match types.len() {
            1 => types.pop()?,
            _ => Node {
                start: first,
                end,
                kind: NodeKind::Intersection(types),
            },
        };
        let value = Box::new(self.deeper(Self::unary)?);
        Some(self.node(start, NodeKind::Cast(Box::new(of_type), value)))
    }

    /// Whether what follows a type in parentheses makes them a cast.
    pub fn is_operand_start(&self) -> bool {
        match self.kind_at(self.at) {
            Kind::Number | Kind::Quoted => true,
            Kind::Word => self.text() != "instanceof",
            Kind::Sign => matches!(self.text(), "(" | "~") || self.is("!") && !self.is("!="),
            _ => false,
        }
    }
}

use super::{MAX_CHAIN, Parser};
use crate::java::formatter::input::{Kind, is_number};
use crate::java::formatter::syntax::{Child, Node, NodeKind};

const ASSIGNMENTS: [&str; 12] = [
    ">>>=", "<<=", ">>=", "+=", "-=", "*=", "/=", "&=", "|=", "^=", "%=", "=",
];

/// Longer operators come before the ones they start with.
const BINARY: [(&str, u8); 19] = [
    ("||", 1),
    ("&&", 2),
    ("==", 6),
    ("!=", 6),
    (">>>", 8),
    ("<<", 8),
    (">>", 8),
    ("<=", 7),
    (">=", 7),
    ("|", 3),
    ("^", 4),
    ("&", 5),
    ("<", 7),
    (">", 7),
    ("+", 9),
    ("-", 9),
    ("*", 10),
    ("/", 10),
    ("%", 10),
];

const INSTANCE_OF: u8 = 7;

/// How tight an operator binds.
pub fn precedence(operator: &str) -> u8 {
    BINARY
        .iter()
        .find(|(sign, _)| *sign == operator)
        .map_or(0, |(_, precedence)| *precedence)
}

impl<'t> Parser<'_, 't> {
    pub fn expression(&mut self) -> Option<Node<'t>> {
        self.deeper(|parser| {
            let start = parser.start();
            let target = parser.ternary()?;
            let Some(operator) = parser.assignment() else {
                return Some(target);
            };
            parser.expect(operator)?;
            let value = Box::new(parser.expression()?);
            Some(parser.node(start, NodeKind::Assign(operator, Box::new(target), value)))
        })
    }

    fn assignment(&self) -> Option<&'static str> {
        let found = ASSIGNMENTS.into_iter().find(|operator| self.is(operator))?;
        (!self.is("==")).then_some(found)
    }

    pub fn ternary(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let condition = self.binary(1)?;
        if !self.takes("?") {
            return Some(condition);
        }
        let then = Box::new(self.expression()?);
        self.expect(":")?;
        let otherwise = Box::new(self.deeper(Self::ternary)?);
        Some(self.node(start, NodeKind::Conditional(Box::new(condition), then, otherwise)))
    }

    fn operator(&self) -> Option<(&'static str, u8)> {
        let found = BINARY.into_iter().find(|(sign, _)| self.is(sign))?;
        (self.assignment().is_none() && !self.is("->")).then_some(found)
    }

    fn binary(&mut self, lowest: u8) -> Option<Node<'t>> {
        let start = self.start();
        let mut left = self.unary()?;
        let mut length = 0;
        loop {
            length += 1;
            if length > MAX_CHAIN {
                return None;
            }
            if lowest <= INSTANCE_OF && self.takes("instanceof") {
                let of = Box::new(self.tested()?);
                left = self.node(start, NodeKind::InstanceOf(Box::new(left), of));
                continue;
            }
            let Some((sign, precedence)) = self.operator().filter(|(_, precedence)| *precedence >= lowest) else {
                return Some(left);
            };
            self.expect(sign)?;
            let right = Box::new(self.deeper(|parser| parser.binary(precedence + 1))?);
            left = self.node(start, NodeKind::Binary(sign, Box::new(left), right));
        }
    }

    pub fn unary(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let Some(sign) = ["++", "--", "+", "-", "!", "~"].into_iter().find(|sign| self.is(sign)) else {
            return self.operand();
        };
        self.expect(sign)?;
        let number = self.text();
        if sign == "-" && self.end() == self.start() && self.kind_at(self.at) == Kind::Number && is_whole(number) {
            self.at += 1;
            let literal = self.node(start, NodeKind::Literal);
            return self.selectors(start, literal);
        }
        let operand = Box::new(self.deeper(Self::unary)?);
        Some(self.node(start, NodeKind::Unary(sign, operand)))
    }

    fn operand(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        if self.is_name() && self.is_lambda_arrow(self.at + 1) {
            return self.lambda();
        }
        if self.is("(") {
            let behind = self.closing() + 1;
            if self.is_lambda_arrow(behind) {
                return self.lambda();
            }
            if let Some(cast) = self.attempt(Self::cast) {
                return Some(cast);
            }
        }
        let primary = self.primary()?;
        self.selectors(start, primary)
    }

    fn primary(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let text = self.text();
        match self.kind_at(self.at) {
            Kind::Number if !is_number(text, false) => return None,
            Kind::Number | Kind::Quoted => {
                self.at += 1;
                return Some(self.node(start, NodeKind::Literal));
            }
            Kind::Sign if text == "(" => {
                self.at += 1;
                let inner = Box::new(self.expression()?);
                self.expect(")")?;
                return Some(self.node(start, NodeKind::Parenthesized(inner)));
            }
            Kind::Sign if text == "@" => return self.typed_primary(),
            Kind::Word => {}
            _ => return None,
        }
        match text {
            "true" | "false" | "null" => {
                self.at += 1;
                Some(self.node(start, NodeKind::Literal))
            }
            "new" => self.creation(start, None),
            "switch" => self.switch(false),
            "this" | "super" => {
                self.at += 1;
                self.named(start, None, Vec::new(), text)
            }
            _ if self.is_primitive() => self.typed_primary(),
            _ => {
                if let Some(typed) = self.attempt(Self::typed_primary) {
                    return Some(typed);
                }
                let name = self.name()?;
                self.named(start, None, Vec::new(), name)
            }
        }
    }

    /// `List<String>::new`, `int[]::clone`, `int.class` and `Name[].class`.
    fn typed_primary(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        if self.is_name() {
            let mut at = self.at + 1;
            while self.is_at(at, ".") && self.is_name_at(at + 1) {
                at += 2;
            }
            if !(self.text_at(at) == "<" || self.is_at(at, "[") && self.is_at(at + 1, "]") || self.is_at(at, "@")) {
                return None;
            }
        }
        let node = self.any_type()?;
        if self.is("::") {
            return Some(*node);
        }
        self.expect(".")?;
        self.expect("class")?;
        Some(self.node(start, NodeKind::Select(node, "class")))
    }

    /// A name, or a call when arguments follow.
    fn named(&mut self, start: usize, on: Option<Child<'t>>, types: Vec<Node<'t>>, name: &'t str) -> Option<Node<'t>> {
        if self.is("(") {
            let arguments = self.arguments()?;
            return Some(self.node(
                start,
                NodeKind::Call {
                    on,
                    types,
                    name,
                    arguments,
                },
            ));
        }
        let kind = match on {
            Some(on) => NodeKind::Select(on, name),
            None => NodeKind::Identifier(name),
        };
        types.is_empty().then(|| self.node(start, kind))
    }

    pub fn arguments(&mut self) -> Option<Vec<Node<'t>>> {
        self.expect("(")?;
        if self.takes(")") {
            return Some(Vec::new());
        }
        let arguments = self.separated(",", Self::expression)?;
        self.expect(")").map(|()| arguments)
    }

    fn selectors(&mut self, start: usize, mut node: Node<'t>) -> Option<Node<'t>> {
        for _ in 0..MAX_CHAIN {
            if matches!(node.kind, NodeKind::Reference { .. }) {
                return Some(node);
            }
            if matches!(node.kind, NodeKind::Postfix(..)) && !self.is("++") && !self.is("--") {
                return Some(node);
            }
            if self.takes("::") {
                let types = if self.is("<") {
                    self.type_arguments()?
                } else {
                    Vec::new()
                };
                let name = if self.is("new") || self.is_name() {
                    self.any_word()
                } else {
                    return None;
                };
                node = self.node(
                    start,
                    NodeKind::Reference {
                        on: Box::new(node),
                        types,
                        name,
                    },
                );
            } else if self.takes(".") {
                if self.is("new") {
                    node = self.creation(start, Some(Box::new(node)))?;
                    continue;
                }
                let types = if self.is("<") {
                    self.type_arguments()?
                } else {
                    Vec::new()
                };
                let is_word = self.is_name() && !self.is("_") || matches!(self.text(), "this" | "super" | "class");
                let name = is_word.then(|| self.any_word())?;
                node = self.named(start, Some(Box::new(node)), types, name)?;
            } else if self.takes("[") {
                let index = Box::new(self.expression()?);
                self.expect("]")?;
                node = self.node(start, NodeKind::Index(Box::new(node), index));
            } else if let Some(sign) = ["++", "--"].into_iter().find(|sign| self.takes(sign)) {
                node = self.node(start, NodeKind::Postfix(sign, Box::new(node)));
            } else {
                return Some(node);
            }
        }
        None
    }
}

fn is_whole(number: &str) -> bool {
    let is_hex = number.starts_with("0x") || number.starts_with("0X");
    let marks: &[char] = if is_hex {
        &['.', 'p', 'P']
    } else {
        &['.', 'e', 'E', 'f', 'F', 'd', 'D']
    };
    !number.contains(marks)
}

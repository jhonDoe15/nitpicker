use crate::java::formatter::doc::{AsLast, Blank, Manner, Opening, ZERO};
use crate::java::formatter::syntax::{Node, NodeKind};
use crate::java::formatter::visit::Visitor;

impl<'t> Visitor<'_, 't> {
    /// The members of a type, with or without the braces around them.
    pub fn body(&mut self, members: &[Node<'t>], has_braces: bool, is_first: bool) {
        if members.is_empty() {
            if has_braces {
                self.empty_body();
            }
            return;
        }
        if has_braces {
            self.builder.space();
            self.opening_brace();
            self.builder.open(Opening::new(ZERO, Manner::Break, AsLast::Always));
        }
        self.builder.open(self.plus(2));
        let mut is_first = is_first;
        let mut was_apart = false;
        for fragments in Self::fragments(members) {
            let member = fragments[0];
            self.drop_semicolons();
            self.builder.forced();
            let variable = match &member.kind {
                NodeKind::Variable(variable) => Some(variable),
                _ => None,
            };
            let is_apart = variable.is_none() || self.has_javadoc(member);
            if is_first {
                self.builder.blank(Blank::Preserve);
            } else if is_apart || was_apart {
                self.builder.blank(Blank::Yes);
            }
            match variable {
                Some(variable) => {
                    let is_vertical = self.is_palantir || Self::has_arguments(&variable.modifiers.annotations);
                    self.variables(&fragments, true, is_vertical);
                }
                None => self.scan(member),
            }
            is_first = false;
            was_apart = is_apart;
        }
        self.drop_semicolons();
        self.builder.forced();
        self.builder.close();
        self.builder.forced();
        if has_braces {
            self.builder.blank(Blank::No);
            self.closing_brace();
            self.builder.close();
        }
    }

    fn empty_body(&mut self) {
        self.builder.space();
        self.opening_brace();
        self.builder.blank(Blank::No);
        self.builder.open(ZERO);
        if self.builder.peek() == ";" {
            self.builder.has_failed |= self.is_palantir;
            self.builder.open(self.plus(2));
            self.drop_semicolons();
            self.builder.close();
            self.builder.forced();
        }
        self.closing_brace();
        self.builder.close();
    }

    fn has_javadoc(&self, member: &Node<'t>) -> bool {
        let token = self.input.token_at(member.start);
        token.is_some_and(|token| token.before.iter().any(|tok| self.input.of(*tok).starts_with("/**")))
    }
}

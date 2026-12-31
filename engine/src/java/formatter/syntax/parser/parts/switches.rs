use crate::java::formatter::syntax::parser::Parser;
use crate::java::formatter::syntax::{Case, Node, NodeKind};

impl<'t> Parser<'_, 't> {
    pub fn switch(&mut self, is_statement: bool) -> Option<Node<'t>> {
        let start = self.start();
        self.expect("switch")?;
        let on = self.condition()?;
        self.expect("{")?;
        let mut cases = Vec::new();
        while !self.takes("}") {
            cases.push(self.case(is_statement)?);
        }
        Some(self.node(start, NodeKind::Switch(on, cases)))
    }

    pub fn case(&mut self, is_statement: bool) -> Option<Case<'t>> {
        let start = self.start();
        let mut labels = Vec::new();
        self.case_arrow = self.arrow_behind_labels();
        if !self.takes("default") {
            self.expect("case")?;
            let is_null = self.is("null");
            labels = self.separated(",", Self::label)?;
            let default = labels
                .iter()
                .position(|label| matches!(label.kind, NodeKind::DefaultLabel));
            if default.is_some_and(|at| !is_null || at != 1 || labels.len() != 2) {
                return None;
            }
        }
        let guard = if self.takes("when") {
            Some(Box::new(self.ternary()?))
        } else {
            None
        };
        let is_rule = self.takes("->");
        let mut body = Vec::new();
        if !is_rule {
            self.expect(":")?;
            while !matches!(self.text(), "}" | "case" | "default") {
                self.block_statement(&mut body)?;
            }
        } else if matches!(self.text(), "{" | "throw") {
            body.push(self.statement()?);
        } else if is_statement {
            body.push(
                self.statement()
                    .filter(|body| matches!(body.kind, NodeKind::Expression(_)))?,
            );
        } else {
            body.push(self.expression()?);
            self.expect(";")?;
        }
        Some(Case {
            start,
            labels,
            guard,
            is_rule,
            body,
        })
    }

    /// The arrow that ends the labels of a case, which starts no lambda; 0 when a colon ends them.
    pub fn arrow_behind_labels(&self) -> usize {
        let mut at = self.at;
        loop {
            match self.text_at(at) {
                "(" => at = self.closing_of(at),
                ":" if self.is_at(at, "::") => at += 1,
                ":" | ";" | "{" | "}" | "" => return 0,
                _ if self.is_at(at, "->") => return at,
                _ => {}
            }
            at += 1;
        }
    }

    /// Whether a name, a bracket or another type follows all type arguments since a place. javac takes the label for an
    /// expression when something else does.
    fn has_plain_generics(&self, start: usize) -> bool {
        let mut depth = 0;
        (start..self.at).all(|at| {
            match self.text_at(at) {
                "<" => depth += 1,
                ">" => depth -= 1,
                _ => {}
            }
            let is_end = self.text_at(at) == ">" && depth == 0;
            !(is_end && matches!(self.text_at(at + 1), "." | "[" | "@"))
        })
    }

    pub fn label(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        if self.takes("default") {
            return Some(self.node(start, NodeKind::DefaultLabel));
        }
        let pattern = self.attempt(|parser| {
            let start = parser.at;
            let pattern = parser.pattern()?;
            if !parser.has_plain_generics(start) {
                return None;
            }
            let is_ended = parser.is("->") || matches!(parser.text(), ":" | "," | "when");
            is_ended.then_some(pattern)
        });
        pattern.or_else(|| self.ternary())
    }
}

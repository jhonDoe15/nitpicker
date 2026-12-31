use super::Parser;
use crate::java::formatter::input::Kind;
use crate::java::formatter::syntax::{Child, Modifiers, Node, NodeKind, Variable};

impl<'t> Parser<'_, 't> {
    pub fn block(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let statements = self.statements_in_braces()?;
        Some(self.node(
            start,
            NodeKind::Block {
                is_static: false,
                statements,
            },
        ))
    }

    pub fn statements_in_braces(&mut self) -> Option<Vec<Node<'t>>> {
        self.expect("{")?;
        let mut statements = Vec::new();
        while !self.takes("}") {
            self.block_statement(&mut statements)?;
        }
        Some(statements)
    }

    pub fn block_statement(&mut self, statements: &mut Vec<Node<'t>>) -> Option<()> {
        if let Some(declared) = self.attempt(Self::local_type) {
            statements.push(declared);
            return Some(());
        }
        if let Some(locals) = self.attempt(Self::locals) {
            statements.extend(locals);
            return self.expect(";");
        }
        let statement = self.statement()?;
        statements.push(statement);
        Some(())
    }

    fn local_type(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let modifiers = self.modifiers()?;
        let is_local = |word: &&str| matches!(*word, "abstract" | "final" | "strictfp");
        (self.is_type_declaration() && self.modifier_words.iter().all(is_local)).then_some(())?;
        self.type_declaration(start, modifiers)
    }

    /// The variables of `Type a, b = 1`, without the sign behind them.
    pub fn locals(&mut self) -> Option<Vec<Node<'t>>> {
        let start = self.start();
        let modifiers = self.local_modifiers()?;
        let of_type = self.plain_type()?;
        let is_declared = self.is_name() && matches!(self.text_at(self.at + 1), "=" | ";" | "," | ":" | "[" | "@");
        is_declared.then_some(())?;
        let locals = self.variables(start, modifiers, of_type)?;
        let is_left_open = |node: &Node| {
            matches!(
                &node.kind,
                NodeKind::Variable(Variable {
                    name: "",
                    value: None,
                    ..
                })
            )
        };
        (self.is(":") || !locals.iter().any(is_left_open)).then_some(locals)
    }

    /// The declared variables from the first name on. All of them start where the declaration does.
    pub fn variables(&mut self, start: usize, modifiers: Modifiers<'t>, of_type: Child<'t>) -> Option<Vec<Node<'t>>> {
        let is_var = matches!(of_type.kind, NodeKind::Identifier("var"));
        let mut modifiers = Some(modifiers);
        self.separated(",", |parser| {
            let name = parser.variable_name()?;
            let own_type = parser.dimensions(start, of_type.clone())?;
            if is_var && matches!(own_type.kind, NodeKind::Array(_)) {
                return None;
            }
            let value = if parser.takes("=") {
                Some(Box::new(parser.initializer()?))
            } else {
                None
            };
            let modifiers = modifiers.take().unwrap_or(Modifiers {
                annotations: Vec::new(),
            });
            let of_type = (!is_var).then_some(own_type);
            Some(parser.node(
                start,
                NodeKind::Variable(Variable {
                    modifiers,
                    of_type,
                    name,
                    receiver: None,
                    value,
                }),
            ))
        })
    }

    pub fn statement(&mut self) -> Option<Node<'t>> {
        self.deeper(|parser| {
            let start = parser.start();
            let kind = parser.statement_kind()?;
            Some(parser.node(start, kind))
        })
    }

    fn boxed_statement(&mut self) -> Option<Child<'t>> {
        self.statement().map(Box::new)
    }

    pub fn condition(&mut self) -> Option<Child<'t>> {
        self.expect("(")?;
        let condition = self.expression()?;
        self.expect(")")?;
        Some(Box::new(condition))
    }

    fn ended(&mut self, kind: NodeKind<'t>) -> Option<NodeKind<'t>> {
        self.expect(";").map(|()| kind)
    }

    fn statement_kind(&mut self) -> Option<NodeKind<'t>> {
        match self.text() {
            "{" => return self.block().map(|block| block.kind),
            "switch" => return self.switch(true).map(|switch| switch.kind),
            "yield" if self.is_yield() => {}
            _ if self.is_name() && self.is_at(self.at + 1, ":") && !self.is_at(self.at + 1, "::") => {
                let name = self.name()?;
                self.expect(":")?;
                return Some(NodeKind::Labeled(name, self.boxed_statement()?));
            }
            ";" | "if" | "while" | "do" | "for" | "synchronized" | "try" | "return" | "throw" | "break"
            | "continue" | "assert" => {}
            _ => {
                let expression = Box::new(self.expression()?);
                return self.ended(NodeKind::Expression(expression));
            }
        }
        match self.any_word() {
            ";" => Some(NodeKind::Empty),
            "if" => {
                let (condition, then) = (self.condition()?, self.boxed_statement()?);
                let otherwise = if self.takes("else") {
                    Some(self.boxed_statement()?)
                } else {
                    None
                };
                Some(NodeKind::If(condition, then, otherwise))
            }
            "while" => Some(NodeKind::While(self.condition()?, self.boxed_statement()?)),
            "do" => {
                let body = self.boxed_statement()?;
                self.expect("while")?;
                let condition = self.condition()?;
                self.ended(NodeKind::Do(body, condition))
            }
            "for" => self.for_loop(),
            "synchronized" => Some(NodeKind::Synchronized(self.condition()?, Box::new(self.block()?))),
            "try" => self.try_statement(),
            "return" => {
                let value = if self.is(";") {
                    None
                } else {
                    Some(Box::new(self.expression()?))
                };
                self.ended(NodeKind::Return(value))
            }
            "throw" => {
                let value = Box::new(self.expression()?);
                self.ended(NodeKind::Throw(value))
            }
            "yield" => {
                let value = Box::new(self.expression()?);
                self.ended(NodeKind::Yield(value))
            }
            "break" => self.jump("break"),
            "continue" => self.jump("continue"),
            _ => {
                let condition = Box::new(self.expression()?);
                let detail = if self.takes(":") {
                    Some(Box::new(self.expression()?))
                } else {
                    None
                };
                self.ended(NodeKind::Assert(condition, detail))
            }
        }
    }

    fn jump(&mut self, word: &'static str) -> Option<NodeKind<'t>> {
        let label = self.name();
        self.ended(NodeKind::Jump(word, label))
    }

    /// Whether javac takes parentheses behind `yield` for the arguments of a call: they hold a comma that is in no other
    /// parentheses, and no arrow follows.
    fn has_arguments(&self, opening: usize) -> bool {
        let closing = self.closing_of(opening);
        let mut at = opening + 1;
        while at < closing && self.text_at(at) != "," {
            at = if self.text_at(at) == "(" {
                self.closing_of(at)
            } else {
                at
            } + 1;
        }
        at < closing && !self.is_at(closing + 1, "->")
    }

    fn is_yield(&self) -> bool {
        let next = self.at + 1;
        match self.text_at(next) {
            "+" | "-" if self.is_at(next, "++") || self.is_at(next, "--") => !self.is_at(next + 2, ";"),
            "(" => !self.has_arguments(next),
            "+" | "-" | "!" | "~" => !self.is_at(next, "+=") && !self.is_at(next, "-="),
            _ => self.kind_at(next) != Kind::Sign,
        }
    }

    fn for_loop(&mut self) -> Option<NodeKind<'t>> {
        self.expect("(")?;
        let mut init = Vec::new();
        if let Some(locals) = self.attempt(Self::locals) {
            init = locals;
            if self.takes(":") {
                let (value, variable) = (Box::new(self.expression()?), Box::new(init.pop()?));
                self.expect(")")?;
                return init
                    .is_empty()
                    .then_some(NodeKind::ForEach(variable, value, self.boxed_statement()?));
            }
        } else if !self.is(";") {
            init = self.separated(",", Self::expression_node)?;
        }
        self.expect(";")?;
        let condition = if self.is(";") {
            None
        } else {
            Some(Box::new(self.expression()?))
        };
        self.expect(";")?;
        let update = if self.is(")") {
            Vec::new()
        } else {
            self.separated(",", Self::expression)?
        };
        self.expect(")")?;
        Some(NodeKind::For {
            init,
            condition,
            update,
            body: self.boxed_statement()?,
        })
    }

    fn expression_node(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let expression = Box::new(self.expression()?);
        Some(self.node(start, NodeKind::Expression(expression)))
    }
}

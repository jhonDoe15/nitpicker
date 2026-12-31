use crate::java::formatter::syntax::parser::Parser;
use crate::java::formatter::syntax::{Catch, Node, NodeKind, Variable};

impl<'t> Parser<'_, 't> {
    pub fn try_statement(&mut self) -> Option<NodeKind<'t>> {
        let mut resources = Vec::new();
        if self.takes("(") {
            while !self.is(")") {
                resources.push(self.resource()?);
                if !self.takes(";") {
                    break;
                }
            }
            self.expect(")")?;
        }
        let body = Box::new(self.block()?);
        let mut catches = Vec::new();
        while self.takes("catch") {
            self.expect("(")?;
            let parameter = self.catch_parameter()?;
            self.expect(")")?;
            catches.push(Catch {
                parameter,
                body: Box::new(self.block()?),
            });
        }
        let finally = if self.takes("finally") {
            Some(Box::new(self.block()?))
        } else {
            None
        };
        Some(NodeKind::Try {
            resources,
            body,
            catches,
            finally,
        })
    }

    fn resource(&mut self) -> Option<Node<'t>> {
        if let Some(mut locals) = self.attempt(Self::locals) {
            return locals.pop().filter(|_| locals.is_empty());
        }
        self.expression()
    }

    fn catch_parameter(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let modifiers = self.local_modifiers()?;
        let from = self.start();
        let mut types = self.separated("|", |parser| parser.any_type().map(|node| *node))?;
        let of_type = match types.len() {
            1 => Box::new(types.pop()?),
            _ => self.child(from, NodeKind::Union(types)),
        };
        let name = self.variable_name()?;
        let variable = Variable {
            modifiers,
            of_type: Some(of_type),
            name,
            receiver: None,
            value: None,
        };
        Some(self.node(start, NodeKind::Variable(variable)))
    }
}

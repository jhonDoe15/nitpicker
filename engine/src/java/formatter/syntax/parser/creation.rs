use super::Parser;
use super::types::annotated;
use crate::java::formatter::syntax::{Child, Modifiers, Node, NodeKind, Variable};

impl<'t> Parser<'_, 't> {
    pub fn lambda(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let mut parameters = Vec::new();
        if self.takes("(") {
            if !self.is(")") {
                parameters = self.separated(",", Self::lambda_parameter)?;
            }
            self.expect(")")?;
        } else {
            parameters.push(self.untyped_parameter()?);
        }
        self.expect("->")?;
        let body = if self.is("{") {
            self.block()?
        } else {
            self.expression()?
        };
        Some(self.node(
            start,
            NodeKind::Lambda {
                parameters,
                body: Box::new(body),
            },
        ))
    }

    fn untyped_parameter(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let name = self.variable_name()?;
        let modifiers = Modifiers {
            start,
            annotations: Vec::new(),
        };
        Some(self.node(
            start,
            NodeKind::Variable(Variable {
                modifiers,
                of_type: None,
                name,
                receiver: None,
                value: None,
            }),
        ))
    }

    fn lambda_parameter(&mut self) -> Option<Node<'t>> {
        let is_untyped = self.is_name() && matches!(self.text_at(self.at + 1), "," | ")");
        if is_untyped {
            self.untyped_parameter()
        } else {
            self.parameter()
        }
    }

    pub fn creation(&mut self, start: usize, outer: Option<Child<'t>>) -> Option<Node<'t>> {
        self.expect("new")?;
        let types = if self.is("<") {
            self.type_arguments()?
        } else {
            Vec::new()
        };
        let annotations = self.annotations()?;
        let of_type = self.element_type()?;
        if self.is("[") || self.is("@") {
            return self.array(start, *annotated(of_type, annotations));
        }
        if matches!(of_type.kind, NodeKind::Primitive(_)) {
            return None;
        }
        let arguments = self.arguments()?;
        let body = if self.is("{") { Some(self.class_body()?) } else { None };
        let (annotations, of_type) = match body {
            Some(_) => (annotations, of_type),
            None => (Vec::new(), annotated(of_type, annotations)),
        };
        Some(self.node(
            start,
            NodeKind::New {
                outer,
                types,
                annotations,
                of_type,
                arguments,
                body,
            },
        ))
    }

    fn array(&mut self, start: usize, of_type: Node<'t>) -> Option<Node<'t>> {
        let mut annotations = Vec::new();
        let mut sizes = Vec::new();
        while self.is("[") || self.is("@") {
            annotations.push(self.annotations()?);
            self.expect("[")?;
            if !self.is("]") {
                sizes.push(self.expression()?);
            }
            self.expect("]")?;
        }
        annotations.retain(|dimension| !dimension.is_empty());
        let mut values = None;
        if sizes.is_empty() {
            let NodeKind::NewArray { values: listed, .. } = self.initializer()?.kind else {
                return None;
            };
            values = listed;
        }
        Some(self.node(
            start,
            NodeKind::NewArray {
                of_type: Some(Box::new(of_type)),
                annotations,
                sizes,
                values,
            },
        ))
    }

    /// The value of a variable: `{ ... }` or an expression.
    pub fn initializer(&mut self) -> Option<Node<'t>> {
        if self.is("{") {
            return self.deeper(|parser| parser.values(Self::initializer));
        }
        self.expression()
    }
}

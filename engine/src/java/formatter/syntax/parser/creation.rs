use super::Parser;
use super::types::annotated;
use crate::java::formatter::syntax::{Child, Modifiers, Node, NodeKind, Variable};

#[derive(PartialEq, Eq)]
enum ParameterKind {
    Name,
    Var,
    Typed,
}

/// Whether a name behind a dot has annotations of its own.
fn has_annotated_name(node: &Node) -> bool {
    match &node.kind {
        NodeKind::Select(on, _) | NodeKind::Generic(on, _) => has_annotated_name(on),
        kind => matches!(kind, NodeKind::Annotated(..)),
    }
}

impl<'t> Parser<'_, 't> {
    pub fn lambda(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let mut parameters = Vec::new();
        if self.takes("(") {
            if !self.is(")") {
                let kind = self.parameter_kind();
                parameters = self.separated(",", |parser| {
                    let is_same = parser.parameter_kind() == kind;
                    is_same.then(|| parser.lambda_parameter()).flatten()
                })?;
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

    /// All parameters of a lambda are names alone, or have `var`, or have a type.
    fn parameter_kind(&mut self) -> ParameterKind {
        if self.is_name() && matches!(self.text_at(self.at + 1), "," | ")") {
            return ParameterKind::Name;
        }
        let start = self.at;
        let is_var = self.modifiers().is_some() && self.is("var") && self.is_name_at(self.at + 1);
        self.at = start;
        if is_var {
            ParameterKind::Var
        } else {
            ParameterKind::Typed
        }
    }

    fn lambda_parameter(&mut self) -> Option<Node<'t>> {
        let kind = self.parameter_kind();
        if kind == ParameterKind::Name {
            return self.untyped_parameter();
        }
        let parameter = self.parameter()?;
        let is_array = kind == ParameterKind::Var && self.text_at(self.at - 1) == "]";
        (!is_array).then_some(parameter)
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
        let is_simple = matches!(&of_type.kind, NodeKind::Identifier(_))
            || matches!(&of_type.kind, NodeKind::Generic(of, _) if matches!(of.kind, NodeKind::Identifier(_)));
        if outer.is_some() && (!is_simple || self.is("[")) {
            return None;
        }
        if self.is("[") || self.is("@") {
            return self.array(start, *annotated(of_type, annotations));
        }
        if matches!(of_type.kind, NodeKind::Primitive(_)) {
            return None;
        }
        if !annotations.is_empty() && has_annotated_name(&of_type) {
            return None;
        }
        let arguments = self.arguments()?;
        let body = if self.is("{") { Some(self.class_body()?) } else { None };
        Some(self.node(
            start,
            NodeKind::New {
                outer,
                types,
                of_type: annotated(of_type, annotations),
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

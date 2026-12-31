use crate::java::formatter::syntax::parser::Parser;
use crate::java::formatter::syntax::{Child, Method, Modifiers, Node, NodeKind, Variable};

impl<'t> Parser<'_, 't> {
    pub fn method(&mut self, start: usize, method: Method<'t>) -> Option<Node<'t>> {
        self.method_of(start, start, method)
    }

    pub fn method_of(&mut self, start: usize, type_start: usize, mut method: Method<'t>) -> Option<Node<'t>> {
        method.name = self.name()?;
        if !method.is_compact {
            (method.receiver, method.parameters) = self.parameters()?;
        }
        if let Some(returns) = method.returns.take() {
            method.returns = Some(self.dimensions(type_start, returns)?);
        }
        method.throws = self.types_behind("throws")?;
        if self.takes("default") {
            method.default = Some(Box::new(self.annotation_value()?));
        }
        if self.is("{") {
            method.body = Some(self.statements_in_braces()?);
        } else {
            self.expect(";")?;
        }
        Some(self.node(start, NodeKind::Method(method)))
    }

    /// The receiver parameter and the others.
    pub fn parameters(&mut self) -> Option<(Option<Child<'t>>, Vec<Node<'t>>)> {
        self.expect("(")?;
        let mut parameters = Vec::new();
        if !self.is(")") {
            parameters = self.separated(",", Self::parameter)?;
        }
        self.expect(")")?;
        let is_receiver = |node: &Node| matches!(&node.kind, NodeKind::Variable(Variable { receiver: Some(_), .. }));
        let receiver = parameters
            .first()
            .is_some_and(is_receiver)
            .then(|| Box::new(parameters.remove(0)));
        Some((receiver, parameters))
    }

    pub fn parameter(&mut self) -> Option<Node<'t>> {
        let start = self.start();
        let modifiers = self.local_modifiers()?;
        let type_start = self.start();
        let of_type = self.plain_type()?;
        let is_spread = self.is("...") || self.is_annotation();
        let of_type = self.spread(type_start, of_type)?;
        let name_start = self.start();
        let mut variable = Variable {
            modifiers,
            of_type: None,
            name: "",
            receiver: None,
            value: None,
        };
        if self.is("this") || self.is_name() && self.is_at(self.at + 1, ".") {
            let mut receiver = NodeKind::Identifier(self.any_word());
            while self.takes(".") {
                let on = self.child(name_start, receiver);
                receiver = NodeKind::Select(on, self.any_word());
            }
            variable.receiver = Some(self.child(name_start, receiver));
        } else {
            variable.name = self.variable_name()?;
        }
        let is_var = matches!(of_type.kind, NodeKind::Identifier("var"));
        let of_type = self.dimensions(type_start, of_type)?;
        if is_spread && self.is(",") {
            return None;
        }
        variable.of_type = (!is_var).then_some(of_type);
        Some(self.node(start, NodeKind::Variable(variable)))
    }
}

impl<'t> Method<'t> {
    pub fn new(
        modifiers: Modifiers<'t>,
        type_parameters: Vec<Node<'t>>,
        returns: Option<Child<'t>>,
        is_compact: bool,
    ) -> Self {
        let (parameters, throws) = (Vec::new(), Vec::new());
        let (name, receiver, default, body) = ("", None, None, None);
        Method {
            modifiers,
            type_parameters,
            returns,
            name,
            is_compact,
            receiver,
            parameters,
            throws,
            default,
            body,
        }
    }
}

use crate::java::formatter::doc::{Blank, Fill, ZERO};
use crate::java::formatter::syntax::{Child, Method, Node, NodeKind, Variable};
use crate::java::formatter::visit::Visitor;
use crate::java::formatter::visit::express::arrays::{Dimensions, extracted};

impl<'t> Visitor<'_, 't> {
    pub fn method(&mut self, method: &Method<'t>) {
        let all = &method.modifiers.annotations;
        let behind = method
            .type_parameters
            .first()
            .map_or(usize::MAX, |parameter| parameter.start);
        let own = all
            .iter()
            .position(|annotation| annotation.start > behind)
            .unwrap_or(all.len());
        let split = self.split(&all[..own]);
        let mut on_type = self.split_modifiers(split, true, None);
        let mut on_return: Vec<&Node> = all[own..].iter().collect();
        if method.type_parameters.is_empty() && method.returns.is_some() {
            on_return = std::mem::take(&mut on_type);
        }
        let mut returns = method.returns.as_deref().map(|returns| extracted(returns, true));
        if returns.is_none() {
            self.vertical_annotations(std::mem::take(&mut on_type));
        }
        self.builder.open(self.plus(4));
        let before_name = self.builder.tag();
        let before_type = self.builder.tag();
        self.builder.open(ZERO);
        let mut is_after_first = !on_type.is_empty();
        self.annotations(on_type, false);
        if !method.type_parameters.is_empty() {
            if is_after_first {
                self.builder.fill(" ");
            }
            self.token("<");
            let indent = self.plus(4);
            self.type_parameters(&method.type_parameters, indent);
            if self.is_palantir && !on_return.is_empty() {
                self.builder.fill(" ");
                self.annotations(std::mem::take(&mut on_return), false);
            }
            is_after_first = true;
        }
        if let Some((base, dimensions)) = &mut returns {
            if is_after_first {
                self.builder.tagged_break(Fill::Independent, " ", before_type);
            }
            is_after_first = true;
            self.builder.open(self.plus_if(before_type));
            if !self.is_palantir {
                self.builder.open(ZERO);
            }
            if !on_return.is_empty() {
                self.annotations(on_return, false);
                self.builder.unified(" ");
            }
            self.scan(base);
            self.dimensions(&[], dimensions);
            if !self.is_palantir {
                self.builder.close();
            }
        }
        if is_after_first {
            self.builder.tagged_break(Fill::Independent, " ", before_name);
        }
        if returns.is_none() {
            self.builder.open(ZERO);
        }
        self.token(method.name);
        if !method.is_compact {
            self.token("(");
        }
        self.builder.close();
        self.builder.close();
        self.builder.open(self.plus_if(before_name));
        self.builder.open(self.plus_if(before_type));
        self.builder.open(ZERO);
        self.signature(method, returns.map(|(_, dimensions)| dimensions));
        self.builder.close();
        self.builder.close();
        self.builder.close();
        if method.body.is_none() {
            self.token(";");
        } else {
            self.builder.space();
            let indent = self.plus(2);
            self.builder.token("{", indent, Some(indent));
        }
        self.builder.close();
        if let Some(body) = &method.body {
            self.method_body(body);
        }
    }

    /// What follows the name: parameters, dimensions, `throws` and `default`.
    fn signature(&mut self, method: &Method<'t>, dimensions: Option<Dimensions<'_, 't>>) {
        if !method.is_compact {
            if !method.parameters.is_empty() || method.receiver.is_some() {
                self.builder.fill("");
                self.formals(method.receiver.as_ref(), &method.parameters, false);
            }
            self.token(")");
        }
        if let Some(mut dimensions) = dimensions {
            self.dimensions(&[], &mut dimensions);
        }
        if !method.throws.is_empty() {
            self.builder.fill(" ");
            self.builder.open(self.plus(4));
            self.token("throws");
            self.builder.fill(" ");
            let fill = if self.is_palantir {
                Fill::Independent
            } else {
                Fill::Unified
            };
            self.list(&method.throws, ",", fill);
            self.builder.close();
        }
        let Some(default) = &method.default else {
            return;
        };
        self.builder.space();
        self.token("default");
        if matches!(default.kind, NodeKind::NewArray { .. }) {
            self.builder.open(self.plus(-4));
            self.builder.space();
        } else {
            self.builder.open(ZERO);
            self.builder.fill(" ");
        }
        self.scan(default);
        self.builder.close();
    }

    fn method_body(&mut self, statements: &[Node<'t>]) {
        if statements.is_empty() {
            self.builder.blank(Blank::No);
        } else {
            self.builder.open(self.plus(2));
            self.builder.forced();
            self.builder.blank(Blank::Preserve);
            self.statements(statements);
            self.builder.close();
            self.builder.forced();
            self.builder.blank(Blank::No);
        }
        self.closing_brace();
    }

    pub fn formals(&mut self, receiver: Option<&Child<'t>>, parameters: &[Node<'t>], is_record: bool) {
        if receiver.is_none() && parameters.is_empty() {
            return;
        }
        self.builder.open(ZERO);
        if let Some(Node {
            kind: NodeKind::Variable(variable),
            ..
        }) = receiver.map(|receiver| &**receiver)
        {
            let trailing = (!parameters.is_empty()).then_some(",");
            self.receiver(variable, trailing);
        }
        for (at, parameter) in parameters.iter().enumerate() {
            if at > 0 || receiver.is_some() {
                self.builder.unified(" ");
            }
            let trailing = (at + 1 < parameters.len()).then_some(",");
            if !(is_record && self.is_palantir) {
                self.declared_with(parameter, None, true, "=", trailing);
                continue;
            }
            let annotation_break = self.builder.tag();
            let apart = || Blank::If(vec![annotation_break]);
            if at > 0 {
                self.builder.blank(apart());
            }
            self.component(parameter, annotation_break, trailing);
            if trailing.is_some() {
                self.builder.blank(apart());
            }
        }
        self.builder.close();
    }

    fn receiver(&mut self, variable: &Variable<'t>, trailing: Option<&'static str>) {
        let of_type = variable.of_type.as_deref();
        self.declare(super::variables::Declared {
            is_parameter: true,
            split: self.split(&variable.modifiers.annotations),
            of_type,
            receiver: variable.receiver.as_deref(),
            trailing,
            ..Default::default()
        });
    }
}

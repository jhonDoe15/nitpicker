use super::modifiers::Split;
use crate::java::formatter::doc::{AsLast, Blank, Fill, Manner, Opening, Tag, ZERO};
use crate::java::formatter::syntax::{Node, NodeKind, Variable};
use crate::java::formatter::visit::Visitor;
use crate::java::formatter::visit::express::arrays::{Dimensions, extracted};

/// The last column at which the break behind the annotations of a record component stays on the line.
const COMPONENT_LIMIT: usize = 60;

#[derive(Default)]
pub struct Declared<'n, 't> {
    pub is_field: bool,
    pub is_parameter: bool,
    pub is_vertical: bool,
    pub split: Split<'n, 't>,
    /// The type, without its dimensions where those are given.
    pub of_type: Option<&'n Node<'t>>,
    pub dimensions: Option<Dimensions<'n, 't>>,
    /// Empty for `_`.
    pub name: &'t str,
    pub receiver: Option<&'n Node<'t>>,
    pub equals: &'static str,
    pub value: Option<&'n Node<'t>>,
    pub trailing: Option<&'static str>,
    /// The break behind the annotations, when its place in the text matters to the caller.
    pub annotation_break: Option<Tag>,
}

impl<'t> Visitor<'_, 't> {
    pub fn declare(&mut self, declared: Declared<'_, 't>) {
        let type_break = self.builder.tag();
        let annotation_break = declared.annotation_break.unwrap_or_else(|| self.builder.tag());
        if declared.is_field {
            self.builder.blank(Blank::If(vec![annotation_break]));
        }
        let has_own_dimensions = declared.dimensions.is_some();
        let mut dimensions = declared.dimensions.unwrap_or_default();
        let is_indented = declared.is_parameter && declared.split.has_annotation();
        self.builder.open(Opening {
            limit: (is_indented && declared.split.is_component).then_some(COMPONENT_LIMIT),
            ..Opening::from(match is_indented && !declared.split.is_component {
                true => self.plus(4),
                false => ZERO,
            })
        });
        let on_type = self.split_modifiers(declared.split, declared.is_vertical, Some(annotation_break));
        let is_var = self.builder.peek() == "var" && (declared.name != "var" || self.builder.peek_at(1) == "var");
        let has_type = declared.of_type.is_some() || is_var;
        self.builder.open(if has_type { self.plus(4) } else { ZERO });
        self.builder.open(ZERO);
        self.builder.open(ZERO);
        self.annotations(on_type, true);
        if is_var {
            self.token("var");
        } else if let Some(of_type) = declared.of_type {
            self.scan(of_type);
            if has_own_dimensions {
                self.builder.open(self.plus(4));
                self.dimensions(&[], &mut dimensions);
                self.builder.close();
            }
        }
        self.builder.close();
        if has_type {
            self.builder.tagged_break(Fill::Independent, " ", type_break);
        }
        self.builder.open(self.plus_if(type_break));
        match declared.receiver {
            Some(receiver) => self.scan(receiver),
            None => self.variable_name(declared.name),
        }
        self.dimensions(&[], &mut dimensions);
        self.builder.close();
        self.builder.close();
        if let Some(value) = declared.value {
            self.initial(declared.equals, value, type_break);
        }
        if let Some(trailing) = declared.trailing {
            self.builder.guess(trailing);
        }
        self.builder.close();
        self.builder.close();
        if declared.is_field {
            self.builder.blank(Blank::If(vec![annotation_break]));
        }
    }

    fn initial(&mut self, equals: &str, value: &Node<'t>, type_break: Tag) {
        self.builder.space();
        self.token(equals);
        if matches!(value.kind, NodeKind::NewArray { of_type: None, .. }) {
            self.builder.open(self.plus(-4));
            self.builder.space();
        } else {
            let indent = self.plus_if(type_break);
            self.builder.open(match self.builder.peek() {
                "switch" if !self.has_plain_switches => Opening::from(indent),
                _ => Opening::new(indent, Manner::InlinePrefix { keeps_indent: true }, AsLast::Never),
            });
            self.builder.fill(" ");
        }
        self.scan(value);
        self.builder.close();
    }

    pub fn variable_name(&mut self, name: &str) {
        self.token(if name.is_empty() { "_" } else { name });
    }

    /// The variables of one declaration.
    pub fn variables(&mut self, fragments: &[&Node<'t>], is_field: bool, is_vertical: bool) {
        let mut variables = Vec::new();
        for fragment in fragments {
            if let NodeKind::Variable(variable) = &fragment.kind {
                variables.push(variable);
            }
        }
        let [variable] = variables[..] else {
            self.many(&variables, is_vertical);
            return;
        };
        let (of_type, dimensions) = variable
            .of_type
            .as_deref()
            .map(|of_type| extracted(of_type, true))
            .unzip();
        let split = self.split(&variable.modifiers.annotations);
        self.declare(Declared {
            is_field,
            is_vertical,
            split,
            of_type,
            dimensions,
            name: variable.name,
            equals: "=",
            value: variable.value.as_deref(),
            trailing: Some(";"),
            ..Declared::default()
        });
    }

    /// A parameter or the variable of a loop.
    pub fn declared_with(
        &mut self,
        node: &Node<'t>,
        value: Option<&Node<'t>>,
        is_parameter: bool,
        equals: &'static str,
        trailing: Option<&'static str>,
    ) {
        let NodeKind::Variable(variable) = &node.kind else {
            return;
        };
        let of_type = variable.of_type.as_deref();
        let (of_type, dimensions) = match self.is_palantir {
            true => (of_type, None),
            false => of_type.map(|of_type| extracted(of_type, true)).unzip(),
        };
        let split = self.split(&variable.modifiers.annotations);
        let name = variable.name;
        let declared = Declared {
            is_parameter,
            split,
            of_type,
            dimensions,
            name,
            equals,
            value,
            trailing,
            ..Declared::default()
        };
        self.declare(declared);
    }

    /// A component of a record, for palantir-java-format.
    pub fn component(&mut self, node: &Node<'t>, annotation_break: Tag, trailing: Option<&'static str>) {
        let NodeKind::Variable(variable) = &node.kind else {
            return;
        };
        let mut split = self.split(&variable.modifiers.annotations);
        split.is_component = true;
        self.declare(Declared {
            is_parameter: true,
            split,
            of_type: variable.of_type.as_deref(),
            name: variable.name,
            equals: "=",
            trailing,
            annotation_break: Some(annotation_break),
            ..Declared::default()
        });
    }

    pub fn resource(&mut self, node: &Node<'t>) {
        let NodeKind::Variable(variable) = &node.kind else {
            return self.scan(node);
        };
        let split = self.split(&variable.modifiers.annotations);
        self.declare(Declared {
            is_parameter: true,
            is_vertical: Self::has_arguments(&variable.modifiers.annotations),
            split,
            of_type: variable.of_type.as_deref(),
            name: variable.name,
            equals: "=",
            value: variable.value.as_deref(),
            ..Declared::default()
        });
    }

    pub fn binding(&mut self, variable: &Variable<'t>) {
        let split = self.split(&variable.modifiers.annotations);
        if self.is_palantir {
            self.builder.open(self.plus(4));
            self.split_modifiers(split, false, None);
            match variable.of_type.as_deref() {
                Some(of_type) => self.scan(of_type),
                None => self.token("var"),
            }
            self.builder.unified(" ");
            self.variable_name(variable.name);
            self.builder.close();
            return;
        }
        let (of_type, name) = (variable.of_type.as_deref(), variable.name);
        self.declare(Declared {
            is_parameter: true,
            split,
            of_type,
            name,
            ..Declared::default()
        });
    }

    fn many(&mut self, variables: &[&Variable<'t>], is_vertical: bool) {
        self.builder.open(ZERO);
        let on_type = self.modifiers(&variables[0].modifiers, is_vertical, None);
        self.annotations(on_type, true);
        self.builder.open(self.plus(4));
        self.builder.open(ZERO);
        let Some(of_type) = variables[0].of_type.as_deref() else {
            self.builder.has_failed = true;
            return;
        };
        let (base, mut dimensions) = extracted(of_type, true);
        self.scan(base);
        let all = dimensions.len();
        self.dimensions(&[], &mut dimensions);
        let on_base = all - dimensions.len();
        for (at, variable) in variables.iter().enumerate() {
            if at > 0 {
                self.token(",");
                let own = variable.of_type.as_deref().map(|of_type| extracted(of_type, false).1);
                dimensions = own.unwrap_or_default();
                dimensions.truncate(dimensions.len().saturating_sub(on_base));
            } else {
                dimensions = extracted(of_type, true).1;
            }
            self.builder.unified(" ");
            self.builder.open(ZERO);
            self.dimensions(&[], &mut dimensions);
            self.variable_name(variable.name);
            self.dimensions(&[], &mut dimensions);
            if let Some(value) = variable.value.as_deref() {
                self.builder.space();
                self.token("=");
                self.builder.open(self.plus(4));
                self.builder.unified(" ");
                self.scan(value);
                self.builder.close();
            }
            self.builder.close();
            if at == 0 {
                self.builder.close();
            }
        }
        self.builder.close();
        self.token(";");
        self.builder.close();
    }
}

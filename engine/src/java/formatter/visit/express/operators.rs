use crate::java::formatter::doc::{Fill, ZERO};
use crate::java::formatter::input::newlines;
use crate::java::formatter::syntax::{Child, Node, NodeKind, precedence};
use crate::java::formatter::visit::Visitor;
use crate::java::formatter::visit::statements::Block;

/// So far to the left that every line starts at the first column.
const FAR_LEFT: i32 = i32::MIN / 4;

impl<'t> Visitor<'_, 't> {
    pub fn expression(&mut self, node: &Node<'t>) {
        match &node.kind {
            NodeKind::Identifier(name) | NodeKind::Primitive(name) => self.token(name),
            NodeKind::AnyPattern => self.token("_"),
            NodeKind::DefaultLabel => self.token("default"),
            NodeKind::Literal => self.literal(node),
            NodeKind::Call { .. } if self.log_statement(node) => {}
            NodeKind::Select(..) | NodeKind::Call { .. } | NodeKind::Index(..) => self.chain(node),
            NodeKind::New { .. } => self.creation(node),
            NodeKind::NewArray { .. } => self.new_array(node, false),
            NodeKind::Lambda { parameters, body } => self.lambda(parameters, body),
            NodeKind::Reference { on, types, name } => {
                self.builder.open(self.plus(4));
                self.scan(on);
                self.builder.unified("");
                self.signs("::");
                let indent = self.plus(4);
                self.type_arguments(types, indent);
                self.token(name);
                self.builder.close();
            }
            NodeKind::Unary(sign, operand) => {
                self.signs(sign);
                let is_signed = matches!(operand.kind, NodeKind::Unary(..))
                    || matches!(operand.kind, NodeKind::Literal) && self.input.text[operand.start..].starts_with('-');
                if matches!(*sign, "+" | "-") && is_signed {
                    self.builder.space();
                }
                self.scan(operand);
            }
            NodeKind::Postfix(sign, operand) => {
                self.scan(operand);
                self.signs(sign);
            }
            NodeKind::Binary(sign, ..) => self.binary(node, precedence(sign)),
            NodeKind::Assign(sign, target, value) => {
                self.builder.open(self.plus(4));
                self.scan(target);
                self.builder.space();
                self.signs(sign);
                self.builder.unified(" ");
                self.scan(value);
                self.builder.close();
            }
            NodeKind::Conditional(condition, then, otherwise) => {
                self.builder.open(self.plus(4));
                self.scan(condition);
                for (sign, value) in [("?", then), (":", otherwise)] {
                    self.builder.unified(" ");
                    self.token(sign);
                    self.builder.space();
                    self.scan(value);
                }
                self.builder.close();
            }
            NodeKind::InstanceOf(value, of) => {
                self.builder.open(self.plus(4));
                self.scan(value);
                self.builder.unified(" ");
                self.builder.open(ZERO);
                self.token("instanceof");
                self.builder.unified(" ");
                self.scan(of);
                self.builder.close();
                self.builder.close();
            }
            NodeKind::Cast(of_type, value) => {
                self.builder.open(self.plus(4));
                self.token("(");
                self.scan(of_type);
                self.token(")");
                self.builder.unified(" ");
                self.scan(value);
                self.builder.close();
            }
            NodeKind::Parenthesized(inner) => {
                self.token("(");
                self.scan(inner);
                self.token(")");
            }
            NodeKind::Switch(on, cases) => self.switch(on, cases),
            NodeKind::Binding(variable) => self.binding(variable),
            NodeKind::RecordPattern(of_type, nested) => {
                self.scan(of_type);
                self.builder.open(self.plus(4));
                self.token("(");
                self.builder.unified("");
                self.list(nested, ",", Fill::Unified);
                self.builder.close();
                self.token(")");
            }
            NodeKind::Annotation(name, arguments) => self.annotation(name, arguments),
            _ => self.of_type(node),
        }
    }

    fn literal(&mut self, node: &Node<'t>) {
        let text = &self.input.text[node.start..node.end];
        if text.starts_with("\"\"\"") && is_flush_left(text) {
            let indent = crate::java::formatter::doc::Indent::Const(FAR_LEFT);
            self.builder.break_op(Fill::Unified, "", indent);
        }
        match text.strip_prefix('-') {
            Some(number) => {
                self.token("-");
                self.token(newlines::trim(number));
            }
            None => self.token(text),
        }
    }

    fn creation(&mut self, node: &Node<'t>) {
        let NodeKind::New {
            outer,
            types,
            annotations,
            of_type,
            arguments,
            body,
        } = &node.kind
        else {
            return;
        };
        self.builder.open(ZERO);
        if let Some(outer) = outer {
            self.scan(outer);
            self.builder.unified("");
            self.token(".");
        }
        self.token("new");
        self.builder.space();
        let indent = self.plus(4);
        self.type_arguments(types, indent);
        if body.is_some() {
            let has_comment = |annotation: &Node| {
                let text = &self.input.text[annotation.start..annotation.end];
                text.contains("//") || text.contains("/*")
            };
            self.builder.has_failed |= annotations.iter().any(has_comment);
            let split = self.split(annotations);
            let on_type = self.split_modifiers(split, false, None);
            self.annotations(on_type, true);
        }
        self.scan(of_type);
        self.arguments(arguments, indent);
        self.builder.close();
        if let Some(body) = body {
            self.body(body, true, true);
        }
    }

    /// Operators that bind equally tight share one level.
    fn binary(&mut self, node: &Node<'t>, tightness: u8) {
        let (mut operands, mut signs) = (Vec::new(), Vec::new());
        collect(node, tightness, &mut operands, &mut signs);
        let is_short = self.has_only_short(operands.iter().copied());
        let fill = if is_short { Fill::Independent } else { Fill::Unified };
        self.builder.open(self.plus(4));
        for (at, operand) in operands.iter().enumerate() {
            if at > 0 {
                self.builder.break_op(fill, " ", ZERO);
                self.signs(signs[at - 1]);
                self.builder.space();
            }
            self.scan(operand);
        }
        self.builder.close();
    }

    fn lambda(&mut self, parameters: &[Node<'t>], body: &Child<'t>) {
        let has_parentheses = self.builder.peek() == "(";
        self.builder.open(if has_parentheses { self.plus(4) } else { ZERO });
        if has_parentheses {
            self.token("(");
        }
        self.list(parameters, ",", Fill::Unified);
        if has_parentheses {
            self.token(")");
        }
        self.builder.close();
        self.builder.space();
        self.signs("->");
        if matches!(body.kind, NodeKind::Block { .. }) {
            self.builder.open(ZERO);
            self.builder.space();
            self.inner_block(
                body,
                Block {
                    collapses: true,
                    ..Block::default()
                },
            );
        } else {
            self.builder.open(self.plus(4));
            self.builder.unified(" ");
            self.scan(body);
        }
        self.builder.close();
    }
}

fn collect<'n, 't>(node: &'n Node<'t>, tightness: u8, operands: &mut Vec<&'n Node<'t>>, signs: &mut Vec<&'static str>) {
    match &node.kind {
        NodeKind::Binary(sign, left, right) if precedence(sign) == tightness => {
            collect(left, tightness, operands, signs);
            signs.push(sign);
            collect(right, tightness, operands, signs);
        }
        _ => operands.push(node),
    }
}

/// Whether a line of a text block starts at the first column.
fn is_flush_left(text: &str) -> bool {
    let lines = newlines::lines(text);
    lines[1..]
        .iter()
        .any(|line| line.starts_with(|first: char| !first.is_whitespace()))
}

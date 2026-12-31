use crate::java::formatter::doc::{AsLast, Fill, Manner, Opening, ZERO};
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
            NodeKind::AnyPattern => {
                self.builder.has_failed |= self.is_palantir;
                self.token("_");
            }
            NodeKind::DefaultLabel => self.token("default"),
            NodeKind::Literal => self.literal(node),
            NodeKind::Call { .. } if self.log_statement(node) => {}
            NodeKind::Select(..) | NodeKind::Call { .. } | NodeKind::Index(..) => self.chain(node),
            NodeKind::New { .. } => self.creation(node),
            NodeKind::NewArray { .. } => self.new_array(node, false),
            NodeKind::Lambda { parameters, body } => self.lambda(parameters, body),
            NodeKind::Reference { on, types, name } => {
                self.builder
                    .open(Opening::new(self.plus(4), Manner::InlineSuffix, AsLast::Inner));
                self.scan(on);
                if self.is_palantir {
                    self.builder.open(ZERO);
                }
                self.builder.unified("");
                self.signs("::");
                let indent = self.plus(4);
                self.type_arguments(types, indent);
                self.token(name);
                if self.is_palantir {
                    self.builder.close();
                }
                self.builder.close();
            }
            NodeKind::Unary(sign, operand) => {
                self.signs(sign);
                let is_signed = matches!(operand.kind, NodeKind::Unary(..))
                    || matches!(operand.kind, NodeKind::Literal) && self.input.text[operand.start..].starts_with('-');
                if matches!(*sign, "+" | "-") && is_signed {
                    self.builder.has_failed |= self.is_palantir && matches!(operand.kind, NodeKind::Literal);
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
                let manner = Manner::InlinePrefix { keeps_indent: false };
                self.builder.open(Opening::new(self.plus(4), manner, AsLast::Never));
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
                let manner = Manner::BreakLast { keeps_indent: true };
                self.builder.open(Opening::new(self.plus(4), manner, AsLast::Always));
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
        if !self.is_palantir && text.starts_with("\"\"\"") && is_flush_left(text) {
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
            of_type,
            arguments,
            body,
        } = &node.kind
        else {
            return;
        };
        let as_last = if body.is_some() { AsLast::Always } else { AsLast::Simple };
        let manner = Manner::BreakLast { keeps_indent: true };
        self.builder.open(Opening::new(ZERO, manner, as_last));
        if let Some(outer) = outer {
            self.scan(outer);
            self.builder.unified("");
            self.token(".");
        }
        self.token("new");
        self.builder.space();
        let indent = self.plus(4);
        self.type_arguments(types, indent);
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
        let is_text = self.is_palantir && self.has_string(node);
        let keeps_lines = is_text && self.line_span(node) > 2;
        let fill = if is_short || is_text {
            Fill::Independent
        } else {
            Fill::Unified
        };
        self.builder
            .open(Opening::new(self.plus(4), Manner::Break, AsLast::Simple));
        let mut is_line_end = false;
        for (at, operand) in operands.iter().enumerate() {
            if at > 0 {
                let fill = if keeps_lines && is_line_end {
                    Fill::Unified
                } else {
                    fill
                };
                self.builder.break_op(fill, " ", ZERO);
                self.signs(signs[at - 1]);
                is_line_end = self.builder.is_at_line_end();
                self.builder.space();
            }
            self.scan(operand);
            is_line_end |= self.builder.is_at_line_end();
        }
        self.builder.close();
    }

    /// Whether a string literal is in the sum.
    fn has_string(&self, node: &Node<'t>) -> bool {
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            match &node.kind {
                NodeKind::Binary("+", left, right) => pending.extend([&**left, &**right]),
                NodeKind::Literal if self.input.text[node.start..].starts_with('"') => return true,
                _ => {}
            }
        }
        false
    }

    /// From the line of the first token to that of the token at the end of the text of a node.
    fn line_span(&self, node: &Node<'t>) -> usize {
        let start = |at: usize| self.input.token_at(at).map(|token| self.input.toks[token.tok].start);
        let last = (node.start..=node.end).rev().find_map(start);
        let ends = start(node.start).zip(last);
        ends.map_or(1, |(first, last)| newlines::count(&self.input.text[first..last]) + 1)
    }

    fn open_lambda_body(&mut self) {
        let manner = Manner::BreakLast { keeps_indent: true };
        self.builder.open(Opening::new(ZERO, manner, AsLast::Always));
        self.builder.space();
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
            self.open_lambda_body();
            self.inner_block(
                body,
                Block {
                    collapses: true,
                    ..Block::default()
                },
            );
        } else if self.is_palantir && matches!(body.kind, NodeKind::Switch(..)) {
            self.open_lambda_body();
            self.scan(body);
        } else {
            let manner = Manner::InlinePrefix { keeps_indent: false };
            self.builder.open(Opening::new(self.plus(4), manner, AsLast::Simple));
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
        .any(|line| line.starts_with(|first| !newlines::is_strippable(first)))
}

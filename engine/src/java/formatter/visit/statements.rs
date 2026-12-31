use super::Visitor;
use crate::java::formatter::doc::{Blank, ZERO};
use crate::java::formatter::syntax::{Child, Node, NodeKind};

/// What a block may keep: no space between the braces when it is empty, and blank lines at its start and end.
#[derive(Clone, Copy, Default)]
pub struct Block {
    pub collapses: bool,
    pub leading: bool,
    pub trailing: bool,
}

fn preserved(is_allowed: bool) -> Blank {
    if is_allowed { Blank::Preserve } else { Blank::No }
}

impl<'t> Visitor<'_, 't> {
    pub fn condition(&mut self, node: &Node<'t>) {
        self.builder.space();
        self.token("(");
        self.scan(node);
        self.token(")");
    }

    /// Prints a statement; false for a node that is none.
    pub fn statement(&mut self, kind: &NodeKind<'t>) -> bool {
        match kind {
            NodeKind::Block { is_static, statements } => self.block(*is_static, statements, Block::default()),
            NodeKind::Empty => self.drop_semicolons(),
            NodeKind::Expression(expression) => {
                self.scan(expression);
                self.token(";");
            }
            NodeKind::Return(value) => self.keyword("return", value.as_ref()),
            NodeKind::Throw(value) => self.keyword("throw", Some(value)),
            NodeKind::Yield(value) => self.keyword("yield", Some(value)),
            NodeKind::Jump(word, label) => self.jump(word, *label),
            NodeKind::Assert(condition, detail) => {
                self.builder.open(ZERO);
                self.token("assert");
                self.builder.space();
                self.builder.open(if detail.is_none() { ZERO } else { self.plus(4) });
                self.scan(condition);
                if let Some(detail) = detail {
                    self.builder.unified(" ");
                    self.token(":");
                    self.builder.space();
                    self.scan(detail);
                }
                self.builder.close();
                self.builder.close();
                self.token(";");
            }
            NodeKind::Labeled(label, statement) => {
                self.builder.open(ZERO);
                self.token(label);
                self.token(":");
                self.builder.forced();
                self.builder.close();
                self.scan(statement);
            }
            NodeKind::If(..) => self.conditional(kind),
            NodeKind::While(condition, body) => {
                self.token("while");
                self.condition(condition);
                self.nested(
                    body,
                    Block {
                        collapses: true,
                        leading: true,
                        trailing: false,
                    },
                );
            }
            NodeKind::Do(body, condition) => {
                self.token("do");
                self.nested(
                    body,
                    Block {
                        collapses: true,
                        leading: true,
                        trailing: true,
                    },
                );
                if matches!(body.kind, NodeKind::Block { .. }) {
                    self.builder.space();
                } else {
                    self.builder.unified(" ");
                }
                self.token("while");
                self.condition(condition);
                self.token(";");
            }
            NodeKind::For {
                init,
                condition,
                update,
                body,
            } => {
                self.for_loop(init, condition.as_ref(), update);
                self.nested(
                    body,
                    Block {
                        collapses: true,
                        leading: true,
                        trailing: false,
                    },
                );
            }
            NodeKind::ForEach(variable, value, body) => {
                self.builder.open(ZERO);
                self.token("for");
                self.builder.space();
                self.token("(");
                self.builder.open(ZERO);
                self.declared_with(variable, Some(value), false, ":", None);
                self.builder.close();
                self.token(")");
                self.builder.close();
                self.nested(
                    body,
                    Block {
                        collapses: true,
                        leading: true,
                        trailing: false,
                    },
                );
            }
            NodeKind::Synchronized(on, body) => {
                self.token("synchronized");
                self.builder.space();
                self.token("(");
                self.builder.open(self.plus(4));
                self.builder.unified("");
                self.scan(on);
                self.builder.close();
                self.token(")");
                self.builder.space();
                self.scan(body);
            }
            NodeKind::Try { .. } => self.try_statement(kind),
            _ => return false,
        }
        true
    }

    fn keyword(&mut self, word: &str, value: Option<&Child<'t>>) {
        self.token(word);
        if let Some(value) = value {
            self.builder.space();
            self.scan(value);
        }
        self.token(";");
    }

    fn jump(&mut self, word: &str, label: Option<&str>) {
        self.builder.open(self.plus(4));
        self.token(word);
        if let Some(label) = label {
            self.builder.unified(" ");
            self.token(label);
        }
        if word == "continue" {
            self.token(";");
        }
        self.builder.close();
        if word == "break" {
            self.token(";");
        }
    }

    fn conditional(&mut self, first: &NodeKind<'t>) {
        self.builder.open(ZERO);
        let mut kind = first;
        let mut is_first = true;
        while let NodeKind::If(condition, then, otherwise) = kind {
            self.token("if");
            self.condition(condition);
            let collapses = is_first && otherwise.is_none();
            self.nested(
                then,
                Block {
                    collapses,
                    leading: true,
                    trailing: otherwise.is_some(),
                },
            );
            let Some(otherwise) = otherwise else {
                break;
            };
            if matches!(then.kind, NodeKind::Block { .. }) {
                self.builder.space();
            } else {
                self.builder.forced();
            }
            self.token("else");
            if matches!(otherwise.kind, NodeKind::If(..)) {
                self.builder.space();
            } else {
                self.nested(
                    otherwise,
                    Block {
                        collapses: false,
                        leading: true,
                        trailing: false,
                    },
                );
            }
            kind = &otherwise.kind;
            is_first = false;
        }
        self.builder.close();
    }

    pub fn inner_block(&mut self, node: &Node<'t>, layout: Block) {
        if let NodeKind::Block { is_static, statements } = &node.kind {
            self.block(*is_static, statements, layout);
        }
    }

    fn block(&mut self, is_static: bool, statements: &[Node<'t>], layout: Block) {
        if is_static {
            self.token("static");
            self.builder.space();
        }
        if layout.collapses && statements.is_empty() {
            self.opening_brace();
            self.builder.blank(Blank::No);
            self.closing_brace();
            return;
        }
        self.builder.open(ZERO);
        self.builder.open(self.plus(2));
        self.opening_brace();
        self.builder.blank(preserved(layout.leading));
        self.statements(statements);
        self.builder.close();
        self.builder.forced();
        self.builder.close();
        self.builder.blank(preserved(layout.trailing));
        self.closing_brace();
    }

    /// The statement of a loop or condition.
    fn nested(&mut self, node: &Node<'t>, layout: Block) {
        if matches!(node.kind, NodeKind::Block { .. }) {
            self.builder.space();
            self.inner_block(node, layout);
            return;
        }
        self.builder.open(self.plus(2));
        self.builder.unified(" ");
        self.scan(node);
        self.builder.close();
    }

    pub fn statements(&mut self, statements: &[Node<'t>]) {
        self.statements_after(statements, false);
    }

    /// The statements, the first of them on the line of what is before it when wanted.
    pub fn statements_after(&mut self, statements: &[Node<'t>], is_first_inline: bool) {
        self.drop_semicolons();
        for (at, fragments) in Self::fragments(statements).into_iter().enumerate() {
            if at > 0 || !is_first_inline {
                self.builder.forced();
            }
            if at > 0 {
                self.builder.blank(Blank::Preserve);
            }
            if let NodeKind::Variable(variable) = &fragments[0].kind {
                let annotations = &variable.modifiers.annotations;
                self.variables(
                    &fragments,
                    false,
                    annotations.len() > 1 || Self::has_arguments(annotations),
                );
            } else {
                self.scan(fragments[0]);
            }
        }
    }

    /// The statements or members; variables that were declared together are one.
    pub fn fragments<'n>(nodes: &'n [Node<'t>]) -> Vec<Vec<&'n Node<'t>>> {
        let mut groups: Vec<Vec<&Node>> = Vec::new();
        for node in nodes {
            let is_variable = matches!(node.kind, NodeKind::Variable(_));
            match groups.last_mut() {
                Some(group) if is_variable && group[0].start == node.start => group.push(node),
                _ => groups.push(vec![node]),
            }
        }
        groups
    }
}

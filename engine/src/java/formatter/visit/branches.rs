use super::Visitor;
use super::declare::variables::Declared;
use super::statements::Block;
use crate::java::formatter::doc::{Fill, ZERO};
use crate::java::formatter::syntax::{Child, Node, NodeKind};

impl<'t> Visitor<'_, 't> {
    pub fn try_statement(&mut self, kind: &NodeKind<'t>) {
        let NodeKind::Try {
            resources,
            body,
            catches,
            finally,
        } = kind
        else {
            return;
        };
        self.builder.open(ZERO);
        self.token("try");
        self.builder.space();
        if !resources.is_empty() {
            self.token("(");
            self.builder.open(if resources.len() > 1 { self.plus(4) } else { ZERO });
            for (at, resource) in resources.iter().enumerate() {
                if at > 0 {
                    self.builder.forced();
                }
                self.resource(resource);
                if self.builder.peek() == ";" {
                    self.token(";");
                    self.builder.space();
                }
            }
            self.token(")");
            self.builder.close();
            self.builder.space();
        }
        let has_more = !catches.is_empty() || finally.is_some();
        self.inner_block(
            body,
            Block {
                collapses: !has_more,
                leading: true,
                trailing: has_more,
            },
        );
        for (at, clause) in catches.iter().enumerate() {
            self.builder.space();
            self.token("catch");
            self.builder.space();
            self.token("(");
            self.builder.open(self.plus(4));
            self.catch_parameter(&clause.parameter);
            self.builder.close();
            self.token(")");
            self.builder.space();
            let trailing = at + 1 < catches.len() || finally.is_some();
            self.inner_block(
                &clause.body,
                Block {
                    collapses: false,
                    leading: true,
                    trailing,
                },
            );
        }
        if let Some(finally) = finally {
            self.builder.space();
            self.token("finally");
            self.builder.space();
            self.inner_block(
                finally,
                Block {
                    collapses: false,
                    leading: true,
                    trailing: false,
                },
            );
        }
        self.builder.close();
    }

    fn catch_parameter(&mut self, node: &Node<'t>) {
        let NodeKind::Variable(variable) = &node.kind else {
            return;
        };
        let Some(Node {
            kind: NodeKind::Union(types),
            ..
        }) = variable.of_type.as_deref()
        else {
            self.builder.fill("");
            self.builder.open(ZERO);
            self.scan(node);
            self.builder.close();
            return;
        };
        self.builder.open(ZERO);
        self.builder.open(ZERO);
        let on_type = self.modifiers(&variable.modifiers, false, None);
        self.annotations(on_type, true);
        for (at, alternative) in types.iter().enumerate() {
            if at > 0 {
                self.builder.unified(" ");
                self.token("|");
                self.builder.space();
            }
            if at + 1 < types.len() {
                self.scan(alternative);
                continue;
            }
            let (of_type, name) = (Some(alternative), variable.name);
            self.declare(Declared {
                of_type,
                name,
                ..Declared::default()
            });
        }
        self.builder.close();
        self.builder.close();
    }

    pub fn for_loop(&mut self, init: &[Node<'t>], condition: Option<&Child<'t>>, update: &[Node<'t>]) {
        self.token("for");
        self.builder.space();
        self.token("(");
        self.builder.open(self.plus(4));
        let is_expression = matches!(init.first().map(|node| &node.kind), Some(NodeKind::Expression(_)));
        self.builder.open(if init.len() > 1 && is_expression {
            self.plus(4)
        } else {
            ZERO
        });
        if is_expression {
            self.builder.open(ZERO);
            for (at, node) in init.iter().enumerate() {
                if at > 0 {
                    self.token(",");
                    self.builder.unified(" ");
                }
                if let NodeKind::Expression(expression) = &node.kind {
                    self.scan(expression);
                }
            }
            self.token(";");
            self.builder.close();
        } else if init.is_empty() {
            self.token(";");
        } else {
            let fragments: Vec<&Node> = init.iter().collect();
            self.variables(&fragments, false, false);
        }
        self.builder.close();
        self.builder.unified(" ");
        if let Some(condition) = condition {
            self.scan(condition);
        }
        self.token(";");
        if update.is_empty() {
            self.builder.space();
        } else {
            self.builder.unified(" ");
            self.builder.open(if update.len() <= 1 { ZERO } else { self.plus(4) });
            self.list(update, ",", Fill::Independent);
            self.builder.guess(";");
            self.builder.close();
        }
        self.builder.close();
        self.token(")");
    }
}

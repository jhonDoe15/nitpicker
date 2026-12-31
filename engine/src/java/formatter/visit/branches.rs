use super::Visitor;
use super::statements::Block;
use crate::java::formatter::doc::{Blank, Fill, ZERO};
use crate::java::formatter::syntax::{Case, Child, Node, NodeKind};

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

    pub fn switch(&mut self, on: &Node<'t>, cases: &[Case<'t>]) {
        self.token("switch");
        self.condition(on);
        self.builder.space();
        self.opening_brace();
        self.builder.blank(Blank::No);
        self.builder.open(self.plus(2));
        for (at, case) in cases.iter().enumerate() {
            if at > 0 {
                self.builder.blank(Blank::Preserve);
            }
            self.case(case);
        }
        self.builder.close();
        self.builder.forced();
        self.builder.blank(Blank::No);
        let indent = self.plus(4);
        self.builder.token("}", indent, None);
    }

    fn case(&mut self, case: &Case<'t>) {
        self.builder.forced();
        self.builder.open(if case.is_rule { self.plus(4) } else { ZERO });
        if case.labels.is_empty() {
            self.token("default");
        } else {
            self.token("case");
            self.builder.open(ZERO);
            self.builder.space();
            self.list(&case.labels, ",", Fill::Unified);
            self.builder.close();
        }
        if let Some(guard) = &case.guard {
            self.builder.fill(" ");
            self.token("when");
            self.builder.space();
            self.scan(guard);
        }
        if !case.is_rule {
            self.token(":");
            self.builder.open(self.plus(2));
            self.statements(&case.body);
            self.builder.close();
            self.builder.close();
            return;
        }
        self.builder.space();
        self.signs("->");
        if matches!(case.body[0].kind, NodeKind::Block { .. }) {
            self.builder.close();
            self.builder.space();
            self.inner_block(
                &case.body[0],
                Block {
                    collapses: true,
                    ..Block::default()
                },
            );
        } else {
            self.builder.unified(" ");
            self.scan(&case.body[0]);
            self.builder.close();
        }
        self.builder.guess(";");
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

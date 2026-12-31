use super::Visitor;
use super::statements::Block;
use crate::java::formatter::doc::{Blank, Fill, Indent, ZERO};
use crate::java::formatter::syntax::{Case, Node, NodeKind};

impl<'t> Visitor<'_, 't> {
    pub fn switch(&mut self, on: &Node<'t>, cases: &[Case<'t>]) {
        if self.is_palantir {
            self.builder.open(ZERO);
        }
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
        let indent = self.plus(if self.is_palantir { 2 } else { 4 });
        self.builder.token("}", indent, None);
        if self.is_palantir {
            self.builder.close();
        }
    }

    fn case(&mut self, case: &Case<'t>) {
        self.builder.forced();
        if self.is_palantir {
            return self.palantir_case(case);
        }
        self.builder.open(if case.is_rule { self.plus(4) } else { ZERO });
        self.labels(case, ZERO);
        if !case.is_rule {
            self.token(":");
            self.builder.open(self.plus(2));
            self.statements(&case.body);
            self.builder.close();
            self.builder.close();
            return;
        }
        self.arrow(case);
        self.builder.guess(";");
    }

    fn palantir_case(&mut self, case: &Case<'t>) {
        let is_wide = case.labels.len() > 1;
        self.labels(case, if is_wide { self.plus(4) } else { ZERO });
        if case.is_rule {
            self.builder.open(self.plus(2));
            self.arrow(case);
            self.builder.guess(";");
            if !self.has_plain_switches {
                let indent = self.plus(-2);
                self.builder.break_op(Fill::Forced, "", indent);
            }
            return;
        }
        self.token(":");
        let is_block = matches!(
            &case.body[..],
            [Node {
                kind: NodeKind::Block { .. },
                ..
            }]
        );
        self.builder.open(if is_block { ZERO } else { self.plus(2) });
        if is_block {
            self.builder.space();
        }
        self.statements_after(&case.body, is_block);
        self.builder.close();
    }

    fn labels(&mut self, case: &Case<'t>, indent: Indent) {
        if case.labels.is_empty() {
            self.token("default");
        } else {
            self.token("case");
            self.builder.open(indent);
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
    }

    fn arrow(&mut self, case: &Case<'t>) {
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
    }
}

use super::{Assertions, Builder, Exit, Target};
use crate::engine::source::{children, named_children};
use tree_sitter::Node;

fn cases(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cases = node.child_by_field_name("body").map_or_default(named_children);
    cases.retain(|case| matches!(case.kind(), "switch_block_statement_group" | "switch_rule"));
    cases
}

fn labels(case: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    children(case).into_iter().filter(|part| part.kind() == "switch_label")
}

fn defaulted(label: Node) -> bool {
    children(label).iter().any(|part| part.kind() == "default")
}

impl<'t> Builder<'t, '_> {
    /// A `switch` used as a statement can match no case when it has no `default`, with arrows too.
    pub(super) fn switch(&mut self, node: Node<'t>, statement: bool) {
        if let Some(condition) = node.child_by_field_name("condition") {
            self.expression(condition);
        }
        if self.setup.assertions == Assertions::Either {
            return self.tested_switch(node);
        }
        let head = self.current;
        let after = self.block();
        let cases = cases(node);
        let blocks: Vec<usize> = cases.iter().map(|_| self.block()).collect();
        let mut written = cases.iter().flat_map(|case| labels(*case));
        let total = written.any(|label| self.text(label).contains("default")) || (self.setup.covered)(node);
        let rules = cases.iter().any(|case| case.kind() == "switch_rule");
        let mut exits = blocks.clone();
        if exits.is_empty() || (!total && (!rules || statement)) {
            exits.push(after);
        }
        self.cfg.blocks[head].exit = Exit::Any(exits);
        self.open_switch(node, after);
        for (position, case) in cases.iter().enumerate() {
            self.current = blocks[position];
            for label in labels(*case) {
                self.step(label);
            }
            self.case(node, *case);
            let through = blocks.get(position + 1).filter(|_| case.kind() != "switch_rule");
            self.jump(through.copied().unwrap_or(after));
        }
        self.close_switch(node, after);
    }

    fn open_switch(&mut self, node: Node<'t>, after: usize) {
        self.targets.push(Target {
            label: None,
            breaks: after,
            continues: None,
            plain: true,
            finals: self.finals.len(),
        });
        self.switches.push((node.id(), after));
    }

    fn close_switch(&mut self, node: Node<'t>, after: usize) {
        self.switches.pop();
        self.targets.pop();
        self.current = after;
        self.step(node);
    }

    /// The body of a case; the expression of an arrow case is a result of the `switch`.
    fn case(&mut self, node: Node<'t>, case: Node<'t>) {
        if case.kind() != "switch_rule" {
            return self.statement(case);
        }
        for part in named_children(case) {
            match part.kind() {
                "switch_label" => {}
                "expression_statement" => {
                    self.parts(part);
                    let value = named_children(part)
                        .into_iter()
                        .find(|value| !value.kind().ends_with("comment"));
                    self.cfg.results.entry(node.id()).or_default().extend(value);
                }
                _ => self.statement(part),
            }
        }
    }

    /// A `switch` as the Checker Framework lowers it for Error Prone: the labels are tested one after the other in
    /// source order with `default` last, each test evaluating the label's constants and its guard on every path
    /// that reaches it, then going to the case body or to the next test; the guard's value decides nothing. The
    /// `default` case, and the last case of one `covered` accepts that has no `default`, are taken without a test.
    /// A statement group runs into the next body, except the `default` one, which leaves the `switch`.
    fn tested_switch(&mut self, node: Node<'t>) {
        let after = self.block();
        let cases = cases(node);
        let bodies: Vec<usize> = cases.iter().map(|_| self.block()).collect();
        let placed = cases.iter().enumerate();
        let placed = placed.flat_map(|(position, case)| labels(*case).map(move |label| (label, position)));
        let (defaults, mut labels): (Vec<_>, Vec<_>) = placed.partition(|(label, _)| defaulted(*label));
        let assumed = defaults.is_empty() && (self.setup.covered)(node);
        let last = defaults.first().copied().or_else(|| labels.pop_if(|_| assumed));
        let last = last.map(|(_, position)| position);
        for (label, position) in labels {
            self.tested_label(label, bodies[position]);
        }
        self.jump(last.map_or(after, |position| bodies[position]));
        self.open_switch(node, after);
        for (position, case) in cases.iter().enumerate() {
            self.current = bodies[position];
            self.case(node, *case);
            let leaves = case.kind() == "switch_rule" || Some(position) == last;
            let through = bodies.get(position + 1).filter(|_| !leaves);
            self.jump(through.copied().unwrap_or(after));
        }
        self.close_switch(node, after);
    }

    fn tested_label(&mut self, label: Node<'t>, body: usize) {
        self.step(label);
        let guard = named_children(label).into_iter().find(|part| part.kind() == "guard");
        if let Some(guard) = guard.and_then(|guard| guard.named_child(0)) {
            self.expression(guard);
        }
        let next = self.block();
        self.leave(Exit::Any(vec![body, next]));
        self.current = next;
    }
}

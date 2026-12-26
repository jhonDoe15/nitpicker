use super::{Builder, Exit, NESTED};
use crate::engine::source::{children, named_children};
use tree_sitter::Node;

impl<'t> Builder<'t, '_> {
    pub(super) fn statement(&mut self, node: Node<'t>) {
        match node.kind() {
            "while_statement" => return self.while_loop(node),
            "do_statement" => return self.do_loop(node),
            "for_statement" => return self.for_loop(node),
            "enhanced_for_statement" => return self.for_each_loop(node),
            _ => self.label = None,
        }
        match node.kind() {
            "local_variable_declaration" => self.variables(node),
            "if_statement" => {
                let arms = ["consequence", "alternative"].map(|field| node.child_by_field_name(field));
                self.arms(Self::field(node, "condition"), arms, Self::statement);
            }
            "labeled_statement" => self.labeled(node),
            "break_statement" | "continue_statement" => self.jumped(node),
            "return_statement" => {
                self.parts(node);
                self.step(node);
                self.unwind(0);
                self.cfg.returns.push(self.current);
                self.leave(Exit::End);
                self.dead();
            }
            "throw_statement" => {
                self.parts(node);
                self.step(node);
                self.leave(Exit::End);
                self.dead();
            }
            "yield_statement" => self.yielded(node),
            "try_statement" | "try_with_resources_statement" => self.guarded(node),
            "switch_expression" => self.switch(node, true),
            "block" | "constructor_body" | "switch_block_statement_group" | "synchronized_statement" => {
                self.nested(node);
            }
            "assert_statement" => self.assertion(node),
            "explicit_constructor_invocation" => {
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.parts(arguments);
                }
                self.step(node);
            }
            kind if NESTED.contains(&kind) => self.step(node),
            _ => self.parts(node),
        }
    }

    /// The statements of a block, or the lock and the block of a `synchronized`.
    fn nested(&mut self, node: Node<'t>) {
        let locks = node.kind() == "synchronized_statement";
        for child in named_children(node) {
            if locks && child.kind() != "block" {
                self.expression(child);
            } else if child.kind() != "switch_label" {
                self.statement(child);
            }
        }
    }

    fn variables(&mut self, node: Node<'t>) {
        for declarator in children(node) {
            if declarator.kind() != "variable_declarator" {
                continue;
            }
            if let Some(value) = declarator.child_by_field_name("value") {
                self.expression(value);
            }
            self.step(declarator);
        }
    }

    fn yielded(&mut self, node: Node<'t>) {
        let value = named_children(node)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"));
        if let Some(value) = value {
            self.expression(value);
            if let Some((switch, _)) = self.switches.last() {
                self.cfg.results.entry(*switch).or_default().push(value);
            }
        }
        match self.switches.last() {
            Some((_, after)) => self.jump(*after),
            None => self.leave(Exit::End),
        }
        self.dead();
    }
}

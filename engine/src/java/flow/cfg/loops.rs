use super::{Builder, Exit, Target};
use crate::engine::source::named_children;
use tree_sitter::Node;

impl<'t> Builder<'t, '_> {
    pub(super) fn while_loop(&mut self, node: Node<'t>) {
        let label = self.label.take();
        let (head, body, after) = (self.block(), self.block(), self.block());
        self.enter(head);
        self.until(Self::field(node, "condition"), body, after, false);
        self.current = body;
        self.label = label;
        self.looped(after, head, node);
        self.jump(head);
        self.current = after;
    }

    pub(super) fn do_loop(&mut self, node: Node<'t>) {
        let (body, tail, after) = (self.block(), self.block(), self.block());
        self.enter(body);
        self.looped(after, tail, node);
        self.enter(tail);
        self.until(Self::field(node, "condition"), body, after, true);
        self.current = after;
    }

    pub(super) fn for_loop(&mut self, node: Node<'t>) {
        let label = self.label.take();
        for start in listed(node, "init") {
            if start.kind() == "local_variable_declaration" {
                self.statement(start);
            } else {
                self.expression(start);
            }
        }
        let (head, body, update, after) = (self.block(), self.block(), self.block(), self.block());
        self.enter(head);
        match node.child_by_field_name("condition") {
            Some(condition) => self.until(condition, body, after, true),
            None => self.jump(body),
        }
        self.current = body;
        self.label = label;
        self.looped(after, update, node);
        self.enter(update);
        for step in listed(node, "update") {
            self.expression(step);
        }
        self.jump(head);
        self.current = after;
    }

    pub(super) fn for_each_loop(&mut self, node: Node<'t>) {
        let label = self.label.take();
        if let Some(value) = node.child_by_field_name("value") {
            self.expression(value);
        }
        let (head, body, after) = (self.block(), self.block(), self.block());
        self.enter(head);
        self.leave(Exit::Any(vec![body, after]));
        self.current = body;
        self.step(node);
        self.label = label;
        self.looped(after, head, node);
        self.jump(head);
        self.current = after;
    }

    pub(super) fn labeled(&mut self, node: Node<'t>) {
        let after = self.block();
        let mut parts = named_children(node)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"));
        let name = parts.next().map(|name| self.text(name).to_string());
        self.targets.push(Target {
            label: name.clone(),
            breaks: after,
            continues: None,
            plain: false,
            finals: self.finals.len(),
        });
        if let Some(inner) = parts.next() {
            self.label = name;
            self.statement(inner);
        }
        self.targets.pop();
        self.enter(after);
    }

    /// A `break` or `continue`.
    pub(super) fn jumped(&mut self, node: Node<'t>) {
        let name = named_children(node)
            .into_iter()
            .find(|part| part.kind() == "identifier")
            .map(|name| self.text(name).to_string());
        match self.target(name.as_deref(), node.kind() == "continue_statement") {
            Some((to, finals)) => {
                self.unwind(finals);
                self.jump(to);
            }
            None => self.leave(Exit::End),
        }
        self.dead();
    }

    fn target(&self, label: Option<&str>, continues: bool) -> Option<(usize, usize)> {
        self.targets.iter().rev().find_map(|target| {
            let fits = match label {
                Some(label) => target.label.as_deref() == Some(label),
                None => target.plain,
            };
            if !fits {
                return None;
            }
            let to = if continues {
                target.continues
            } else {
                Some(target.breaks)
            };
            to.map(|to| (to, target.finals))
        })
    }

    fn looped(&mut self, breaks: usize, continues: usize, node: Node<'t>) {
        let label = self.label.take();
        self.targets.push(Target {
            label,
            breaks,
            continues: Some(continues),
            plain: true,
            finals: self.finals.len(),
        });
        if let Some(body) = node.child_by_field_name("body") {
            self.statement(body);
        }
        self.targets.pop();
    }
}

fn listed<'t>(node: Node<'t>, field: &str) -> Vec<Node<'t>> {
    node.children_by_field_name(field, &mut node.walk()).collect()
}

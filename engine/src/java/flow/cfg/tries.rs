use super::{Builder, Catch, Exit};
use crate::engine::source::{children, named_children};
use tree_sitter::Node;

fn caught(clause: Node<'_>) -> Vec<Node<'_>> {
    let parameter = children(clause)
        .into_iter()
        .find(|part| part.kind() == "catch_formal_parameter");
    let listed =
        parameter.and_then(|parameter| children(parameter).into_iter().find(|part| part.kind() == "catch_type"));
    listed.map_or_default(named_children)
}

/// A `finally`, the block that leads to it when the `try` ends normally and the one for an exception.
struct Last<'t> {
    clause: Node<'t>,
    landing: usize,
    thrown: usize,
}

impl<'t> Builder<'t, '_> {
    pub(super) fn guarded(&mut self, node: Node<'t>) {
        let after = self.block();
        let parts = children(node);
        let clauses = parts.iter().filter(|part| part.kind() == "catch_clause");
        let last = parts.iter().find(|part| part.kind() == "finally_clause");
        let last = last.map(|clause| Last {
            clause: *clause,
            landing: self.block(),
            thrown: self.block(),
        });
        let handlers: Vec<(Node, usize)> = clauses.map(|clause| (*clause, self.block())).collect();
        let next = last.as_ref().map_or(after, |last| last.landing);
        let everything = last.as_ref().map(|last| Catch {
            block: last.thrown,
            types: Vec::new(),
        });
        let typed = handlers.iter().map(|(clause, block)| Catch {
            block: *block,
            types: caught(*clause),
        });
        self.handlers.push(typed.chain(everything.clone()).collect());
        let open = self.handlers.len() - 1;
        let marked = self.finals.len();
        self.finals.extend(last.as_ref().map(|last| (last.clause, open)));
        self.tried(node);
        self.jump(next);
        self.handlers.pop();
        self.handlers.push(everything.into_iter().collect());
        for (clause, handler) in handlers {
            self.handle(handler);
            self.catch(clause);
            self.jump(next);
        }
        self.handlers.pop();
        self.finals.truncate(marked);
        if let Some(last) = last {
            self.finish(&last, after);
        }
        self.current = after;
    }

    fn tried(&mut self, node: Node<'t>) {
        let body = self.block();
        self.enter(body);
        let resources = node.child_by_field_name("resources").map_or_default(named_children);
        for resource in resources.into_iter().filter(|part| part.kind() == "resource") {
            match resource.child_by_field_name("value") {
                Some(value) => {
                    self.expression(value);
                    self.step(resource);
                }
                None => self.parts(resource),
            }
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.statement(body);
        }
    }

    fn catch(&mut self, clause: Node<'t>) {
        let parameter = children(clause)
            .into_iter()
            .find(|part| part.kind() == "catch_formal_parameter");
        if let Some(parameter) = parameter {
            self.step(parameter);
        }
        if let Some(body) = clause.child_by_field_name("body") {
            self.statement(body);
        }
    }

    fn finish(&mut self, last: &Last<'t>, after: usize) {
        self.handle(last.landing);
        self.every(last.clause);
        self.jump(after);
        let outer = self.copy;
        self.copies += 1;
        self.copy = self.copies;
        self.handle(last.thrown);
        self.every(last.clause);
        self.leave(Exit::End);
        self.copy = outer;
    }

    fn every(&mut self, clause: Node<'t>) {
        for part in named_children(clause) {
            self.statement(part);
        }
    }

    /// Lowers once more the `finally` bodies that a jump out of their `try` passes through, innermost first.
    pub(super) fn unwind(&mut self, keep: usize) {
        let passed: Vec<(Node<'t>, usize)> = self.finals.drain(keep..).collect();
        let outer = (self.copy, std::mem::take(&mut self.handlers));
        let mut frames = outer.1.clone();
        for (position, (last, open)) in passed.iter().enumerate().rev() {
            frames.truncate(*open);
            self.handlers = frames.clone();
            self.finals.truncate(keep);
            self.finals.extend(passed[..position].iter().copied());
            self.copies += 1;
            self.copy = self.copies;
            let inner = self.block();
            self.enter(inner);
            self.every(*last);
        }
        self.finals.truncate(keep);
        self.finals.extend(passed);
        self.copy = outer.0;
        self.handlers = outer.1;
    }
}

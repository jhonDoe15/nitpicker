use super::{Assertions, Builder, Exit, unwrap};
use tree_sitter::Node;

impl<'t> Builder<'t, '_> {
    pub(super) fn test(&mut self, node: Node<'t>, holds: usize, fails: usize) {
        let node = unwrap(node);
        let operator = node.child_by_field_name("operator").map(|operator| operator.kind());
        match (node.kind(), operator) {
            ("binary_expression", Some("&&")) => {
                let middle = self.block();
                self.test(node.child_by_field_name("left").expect("left"), middle, fails);
                self.current = middle;
                self.test(node.child_by_field_name("right").expect("right"), holds, fails);
            }
            ("binary_expression", Some("||")) => {
                let middle = self.block();
                self.test(node.child_by_field_name("left").expect("left"), holds, middle);
                self.current = middle;
                self.test(node.child_by_field_name("right").expect("right"), holds, fails);
            }
            ("unary_expression", Some("!")) => {
                self.test(node.child_by_field_name("operand").expect("operand"), fails, holds);
            }
            _ => {
                self.expression(node);
                self.leave(Exit::Branch(node, holds, fails));
            }
        }
    }

    /// A loop condition. One that is the literal `true` never lets the loop end by itself, except in `maybe` mode
    /// where only a `while` loop knows it (`tested`: a `do` or `for` loop's condition is always tested there).
    pub(super) fn until(&mut self, condition: Node<'t>, body: usize, after: usize, tested: bool) {
        let plain = unwrap(condition);
        if plain.kind() == "true" && !(tested && self.setup.assertions == Assertions::Either) {
            self.step(plain);
            self.jump(body);
        } else {
            self.test(condition, body, after);
        }
    }

    pub(super) fn joined(&mut self, node: Node<'t>) {
        let (holds, fails, after) = (self.block(), self.block(), self.block());
        self.test(node, holds, fails);
        self.cfg.blocks[holds].exit = Exit::Jump(after);
        self.cfg.blocks[fails].exit = Exit::Jump(after);
        self.current = after;
        self.step(node);
    }

    /// Lowers each arm from the block its side of the test goes to, and goes on after them.
    pub(super) fn arms(&mut self, test: Node<'t>, arms: [Option<Node<'t>>; 2], lower: fn(&mut Self, Node<'t>)) {
        let (holds, fails, after) = (self.block(), self.block(), self.block());
        self.test(test, holds, fails);
        for (block, arm) in [holds, fails].into_iter().zip(arms) {
            self.current = block;
            if let Some(arm) = arm {
                lower(self, arm);
            }
            self.jump(after);
        }
        self.current = after;
    }

    /// The statement is a step on both sides of a test that is known to run, for an analysis that wants to know a
    /// test was written there. Otherwise the test runs on one path and is skipped on the other.
    pub(super) fn assertion(&mut self, node: Node<'t>) {
        let known = self.setup.assertions == Assertions::On;
        let Some(test) = node.named_child(0).filter(|_| self.setup.assertions != Assertions::Off) else {
            return self.step(node);
        };
        let check = (!known).then(|| self.block());
        let (holds, fails, after) = (self.block(), self.block(), self.block());
        if let Some(check) = check {
            self.leave(Exit::Any(vec![check, after]));
            self.current = check;
        }
        self.test(test, holds, fails);
        self.current = fails;
        if let Some(message) = node.named_child(1) {
            self.expression(message);
        }
        if known {
            self.step(node);
        }
        self.leave(Exit::End);
        self.current = holds;
        if known {
            self.step(node);
        }
        self.jump(after);
        self.current = after;
    }
}

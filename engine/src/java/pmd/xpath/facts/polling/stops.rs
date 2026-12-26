//! Which ways out of a worker's loop are its stop check, and whether the loop itself can set the flag it tests.
use super::{BRANCHES, LOOPS, UNITS};
use crate::java::pmd::tree::{ROOT, Value};
use crate::java::pmd::xpath::eval::Machine;
use std::collections::HashSet;
use std::sync::Arc;

const SETTERS: &[&str] = &[
    "set",
    "compareAndSet",
    "weakCompareAndSet",
    "getAndSet",
    "lazySet",
    "setPlain",
    "setOpaque",
    "setRelease",
];

impl Machine<'_, '_> {
    /// Whether no branch of the body leaves the loop, or every one that does is a stop check written in the body: an
    /// `if` without `else` among the body's statements whose flag somebody can set, and the loop does not. A `throw`
    /// under a branch is then another way out.
    pub(super) fn only_stops(&self, body: u32) -> bool {
        let leaving = |name: &str| matches!(name, "BreakStatement" | "ReturnStatement");
        let exits: Vec<u32> = self
            .below(body)
            .filter(|node| self.exit_of(*node, body, &leaving))
            .collect();
        if exits.is_empty() {
            return true;
        }
        let thrown = |name: &str| name == "ThrowStatement";
        let guarded = |exit: &u32| self.stop_test(*exit, body).is_some_and(|test| self.sound(test, body));
        exits.iter().all(guarded) && !self.below(body).any(|node| self.exit_of(node, body, &thrown))
    }

    /// Whether the node is such a statement under a branch of this loop.
    fn exit_of(&self, node: u32, body: u32, kind: &dyn Fn(&str) -> bool) -> bool {
        if !kind(self.name(node)) {
            return false;
        }
        let mut at = self.parent(node);
        while at != body && at != ROOT {
            if BRANCHES.contains(&self.name(at)) {
                return true;
            }
            if LOOPS.contains(&self.name(at)) || UNITS.contains(&self.name(at)) {
                return false;
            }
            at = self.parent(at);
        }
        false
    }

    /// The signal the `if` around the exit tests, when that `if` has no `else` and is a statement of the body.
    fn stop_test(&self, exit: u32, body: u32) -> Option<u32> {
        let mut at = self.parent(exit);
        if at != ROOT && self.name(at) == "Block" {
            at = self.parent(at);
        }
        if at == ROOT || self.name(at) != "IfStatement" || self.parent(at) != body {
            return None;
        }
        match self.tree.nodes[at as usize].children.as_slice() {
            [test, _] if self.signal(*test, body) => Some(*test),
            _ => None,
        }
    }

    /// Whether no flag the test reads is set by a method the body calls, and each private one is set somewhere. The
    /// flag and the methods may belong to the class of the loop or to one around it.
    fn sound(&self, test: u32, body: u32) -> bool {
        let classes = self.classes_around(body);
        let reads = std::iter::once(test).chain(self.below(test));
        let flags = reads.filter(|node| matches!(self.name(*node), "VariableAccess" | "FieldAccess"));
        let called = self.called_from(body, &classes);
        flags.filter_map(|flag| self.text_of(flag, "Name")).all(|flag| {
            !called.iter().any(|method| self.writes(*method, &flag))
                && classes
                    .iter()
                    .all(|class| !self.private_field(*class, &flag) || self.writes(*class, &flag))
        })
    }

    fn classes_around(&self, node: u32) -> Vec<u32> {
        let kinds = ["ClassBody", "EnumBody", "RecordBody"];
        let around = std::iter::successors(self.enclosing(node, &kinds), |class| self.enclosing(*class, &kinds));
        around.collect()
    }

    /// The methods of those classes the node calls on itself or on an enclosing instance, and those they call.
    fn called_from(&self, node: u32, classes: &[u32]) -> HashSet<u32> {
        let methods: Vec<u32> = classes
            .iter()
            .flat_map(|class| self.kids_named(*class, "MethodDeclaration"))
            .collect();
        let mut seen: HashSet<u32> = HashSet::new();
        let mut pending = vec![node];
        while let Some(scope) = pending.pop() {
            let names = self.own_calls(scope);
            let called = |method: &u32| self.text_of(*method, "Name").is_some_and(|name| names.contains(&name));
            pending.extend(
                methods
                    .iter()
                    .copied()
                    .filter(called)
                    .filter(|method| seen.insert(*method)),
            );
        }
        seen
    }

    /// The names of the methods the code calls on its own object or an enclosing one.
    fn own_calls(&self, scope: u32) -> HashSet<Arc<str>> {
        let calls = self.below(scope).filter(|node| {
            let first = self.tree.nodes[*node as usize].children.first();
            let own = ["ArgumentList", "TypeArguments", "ThisExpression"];
            self.name(*node) == "MethodCall" && first.is_some_and(|first| own.contains(&self.name(*first)))
        });
        calls.filter_map(|call| self.text_of(call, "MethodName")).collect()
    }

    /// Whether the node assigns the name, steps it, or calls a setter of an atomic on it.
    pub(super) fn writes(&self, scope: u32, name: &Arc<str>) -> bool {
        let named = |access: Option<&u32>| {
            access.is_some_and(|access| {
                matches!(self.name(*access), "VariableAccess" | "FieldAccess")
                    && self.text_of(*access, "Name").as_ref() == Some(name)
            })
        };
        self.below(scope).any(|node| {
            let writes = match self.name(node) {
                "AssignmentExpression" => true,
                "UnaryExpression" => matches!(self.text_of(node, "Operator").as_deref(), Some("++" | "--")),
                "MethodCall" => self
                    .text_of(node, "MethodName")
                    .is_some_and(|called| SETTERS.contains(&&*called)),
                _ => false,
            };
            writes && named(self.tree.nodes[node as usize].children.first())
        })
    }

    fn private_field(&self, class: u32, name: &Arc<str>) -> bool {
        self.kids_named(class, "FieldDeclaration")
            .into_iter()
            .any(|declaration| {
                let declared = self
                    .kids_named(declaration, "VariableDeclarator")
                    .iter()
                    .any(|declarator| {
                        let ids = self.kids_named(*declarator, "VariableId");
                        ids.iter().any(|id| self.text_of(*id, "Name").as_ref() == Some(name))
                    });
                let visibility = self.tree.attribute(self.file, declaration, "Visibility");
                declared && matches!(visibility, Some(Value::Text(seen)) if seen.as_ref() == "private")
            })
    }
}

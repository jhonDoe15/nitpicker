//! `nitpicker:polling()`: whether a loop is a worker's polling loop, which runs for the life of the worker rather than
//! once per item. The effects pass asks the same of bytecode (`effects::flow::loops::Loop::polling`).
use super::super::eval::Machine;
use crate::java::context::lifecycle::{signal_owner, worker_body, ATOMIC_FLAG, STOP_SIGNALS, WORKER_STARTS};
use crate::java::pmd::tree::{Value, ROOT};

pub(super) const LOOPS: &[&str] = &["WhileStatement", "DoStatement", "ForStatement", "ForeachStatement"];
pub(super) const UNITS: &[&str] = &["MethodDeclaration", "ConstructorDeclaration", "Initializer", "LambdaExpression"];
const BRANCHES: &[&str] = &["IfStatement", "SwitchStatement", "SwitchExpression", "ConditionalExpression"];

impl<'a, 't> Machine<'a, 't> {
    /// The loop runs in a worker body (`run()`, or a lambda handed to an executor or thread) and every way out of it
    /// tests a stop signal: `true`, a boolean field, an `AtomicBoolean` field's `get()`, or a call of
    /// `context::lifecycle::STOP_SIGNALS`, joined by `!`, `&&` and `||`. A `break` or `return` under an `if` of the
    /// body itself that has no `else` and tests such a signal is that test written in the body; one under any other
    /// branch is a way out the rule cannot read, so such a loop is not polling.
    pub fn polling(&self, node: u32) -> bool {
        let kids = &self.tree.nodes[node as usize].children;
        let test = match self.name(node) {
            "WhileStatement" => kids.first().copied(),
            "DoStatement" => kids.last().copied(),
            "ForStatement" if kids.len() == 1 => None,
            _ => return false,
        };
        let Some(body) = kids.iter().copied().find(|kid| Some(*kid) != test) else { return false };
        self.in_worker(node) && test.is_none_or(|test| self.signal(test, body)) && !self.other_exit(body)
    }

    fn enclosing(&self, node: u32, names: &[&str]) -> Option<u32> {
        let mut at = self.parent(node);
        while at != ROOT {
            if names.contains(&self.name(at)) {
                return Some(at);
            }
            at = self.parent(at);
        }
        None
    }

    fn in_worker(&self, node: u32) -> bool {
        let Some(unit) = self.enclosing(node, UNITS) else { return false };
        match self.name(unit) {
            "MethodDeclaration" => {
                let name = self.text_of(unit, "Name");
                let arity = matches!(self.tree.attribute(self.file, unit, "Arity"), Some(Value::Whole(0)));
                let void = !self.kids_named(unit, "VoidType").is_empty();
                name.is_some_and(|name| worker_body(&name, arity && void))
            }
            "LambdaExpression" => {
                let list = self.parent(unit);
                let call = if list == ROOT || self.name(list) != "ArgumentList" { ROOT } else { self.parent(list) };
                match if call == ROOT { "" } else { self.name(call) } {
                    "MethodCall" => self.text_of(call, "MethodName").is_some_and(|name| WORKER_STARTS.contains(&&*name)),
                    "ConstructorCall" => self.kids_named(call, "ClassType").iter().any(|kind| self.text_of(*kind, "SimpleName").as_deref() == Some("Thread")),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn signal(&self, node: u32, body: u32) -> bool {
        let kids = &self.tree.nodes[node as usize].children;
        let operator = self.text_of(node, "Operator");
        match (self.name(node), operator.as_deref()) {
            ("UnaryExpression", Some("!")) => kids.iter().all(|kid| self.signal(*kid, body)),
            ("InfixExpression", Some("&&" | "||")) => kids.iter().all(|kid| self.signal(*kid, body)),
            ("BooleanLiteral", _) => self.flag_of(node, "True"),
            ("VariableAccess" | "FieldAccess", _) => {
                self.field_kind(node).is_some_and(|(primitive, _)| primitive) && !self.assigned_in(body, self.text_of(node, "Name"))
            }
            ("MethodCall", _) => {
                let name = self.text_of(node, "MethodName");
                let bare = self.kids_named(node, "ArgumentList").iter().all(|list| self.tree.nodes[*list as usize].children.is_empty());
                let receiver = kids.first().copied().filter(|first| self.name(*first) != "ArgumentList");
                let atomic = || receiver.and_then(|receiver| self.field_kind(receiver)).is_some_and(|(_, atomic)| atomic);
                let jdk = || receiver.and_then(|receiver| self.class_name(self.node_type(receiver))).is_none_or(|owner| signal_owner(&owner));
                bare && name.is_some_and(|name| (STOP_SIGNALS.contains(&&*name) && jdk()) || (&*name == "get" && atomic()))
            }
            _ => false,
        }
    }

    /// For an access of a field of an enclosing class: whether the field is a `boolean`, and whether it is an
    /// `AtomicBoolean`.
    fn field_kind(&self, access: u32) -> Option<(bool, bool)> {
        let name = self.text_of(access, "Name")?;
        if self.name(access) == "FieldAccess" {
            let first = self.tree.nodes[access as usize].children.first().copied()?;
            if self.name(first) != "ThisExpression" {
                return None;
            }
        } else if self.enclosing(access, UNITS).is_some_and(|unit| self.hides(self.enclosing(unit, &UNITS[..3]).unwrap_or(unit), &name)) {
            return None;
        }
        let mut body = self.enclosing(access, &["ClassBody"]);
        while let Some(at) = body {
            for declaration in self.kids_named(at, "FieldDeclaration") {
                let declared = self.kids_named(declaration, "VariableDeclarator").iter().any(|declarator| {
                    self.kids_named(*declarator, "VariableId").iter().any(|id| self.text_of(*id, "Name").as_deref() == Some(&*name))
                });
                if declared {
                    let primitive = self.kids_named(declaration, "PrimitiveType").iter().any(|kind| self.text_of(*kind, "Kind").as_deref() == Some("boolean"));
                    let atomic = self.kids_named(declaration, "ClassType").iter().any(|kind| self.text_of(*kind, "SimpleName").as_deref() == ATOMIC_FLAG.rsplit('.').next());
                    return Some((primitive, atomic));
                }
            }
            body = self.enclosing(at, &["ClassBody"]);
        }
        None
    }

    fn assigned_in(&self, body: u32, name: Option<std::sync::Arc<str>>) -> bool {
        self.below(body).any(|node| {
            let writes = match self.name(node) {
                "AssignmentExpression" => true,
                "UnaryExpression" => matches!(self.text_of(node, "Operator").as_deref(), Some("++" | "--")),
                _ => false,
            };
            writes
                && self.tree.nodes[node as usize].children.first().is_some_and(|target| {
                    matches!(self.name(*target), "VariableAccess" | "FieldAccess") && self.text_of(*target, "Name") == name
                })
        })
    }

    /// Whether the exit sits under an `if` without `else` that is a statement of the loop body and tests a stop
    /// signal.
    fn guarded_stop(&self, exit: u32, body: u32) -> bool {
        let mut at = self.parent(exit);
        if at != ROOT && self.name(at) == "Block" {
            at = self.parent(at);
        }
        if at == ROOT || self.name(at) != "IfStatement" || self.parent(at) != body {
            return false;
        }
        match self.tree.nodes[at as usize].children.as_slice() {
            [test, _] => self.signal(*test, body),
            _ => false,
        }
    }

    fn other_exit(&self, body: u32) -> bool {
        let exits = self.below(body).filter(|node| matches!(self.name(*node), "BreakStatement" | "ReturnStatement"));
        exits.filter(|exit| !self.guarded_stop(*exit, body)).any(|exit| {
            let mut at = self.parent(exit);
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
        })
    }
}

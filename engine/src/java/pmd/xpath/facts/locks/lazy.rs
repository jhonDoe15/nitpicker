//! The double-checked lazy initialisation of a private `volatile` field, the first shape of `nitpicker:inMemoryLock()`.
use super::super::changes::Use;
use super::Monitor;
use crate::java::pmd::xpath::eval::Machine;
use std::sync::Arc;

impl Machine<'_, '_> {
    pub fn lazy_init(&self, statement: u32, block: u32, monitor: Monitor) -> bool {
        self.lazy_target(statement, block)
            .is_some_and(|(target, name)| self.set_once(target, &name, monitor))
    }

    /// The field a block fills under two `null` checks, one around the block and one in it, with the target of the
    /// assignment.
    fn lazy_target(&self, statement: u32, block: u32) -> Option<(u32, Arc<str>)> {
        let outer = self.above(statement).filter(|outer| self.name(*outer) == "Block")?;
        self.only_kid(outer)?;
        let (name, checked) = self.null_check(self.above(outer)?)?;
        let inner = self.only_kid(block)?;
        let (again, then) = self.null_check(inner)?;
        if checked != outer || again != name {
            return None;
        }
        let set = if self.name(then) == "Block" {
            self.only_kid(then)?
        } else {
            then
        };
        let assignment = self
            .first_kid(set)
            .filter(|_| self.name(set) == "ExpressionStatement")?;
        let plain = self.name(assignment) == "AssignmentExpression"
            && self.text_of(assignment, "Operator").as_deref() == Some("=");
        let target = self.first_kid(assignment).filter(|_| plain)?;
        self.names_own(target, &name).then_some((target, name))
    }

    /// Whether the target is a private `volatile` field that no other code outside the construction changes.
    fn set_once(&self, target: u32, name: &str, monitor: Monitor) -> bool {
        let Some((_, body)) = self.nearest_unit(target).and_then(|unit| self.body_of(unit)) else {
            return false;
        };
        let Some(field) = self.own_field(body, name) else {
            return false;
        };
        if !field.private || !field.volatile || field.final_ || field.is_static != self.static_monitor(monitor) {
            return false;
        }
        self.accesses(body, name)
            .filter(|access| *access != target)
            .all(|access| {
                let unit = self.nearest_unit(access);
                !matches!(self.use_of(access), Use::Write | Use::Change)
                    || unit.is_some_and(|unit| self.parent(unit) == body && self.constructs(unit, field.is_static))
            })
    }

    /// The field an `if` with no `else` tests for `null` (`f == null`), and what it runs then.
    fn null_check(&self, statement: u32) -> Option<(Arc<str>, u32)> {
        let [test, then] = *self.kids(statement) else {
            return None;
        };
        let compares = self.name(statement) == "IfStatement"
            && self.name(test) == "InfixExpression"
            && self.text_of(test, "Operator").as_deref() == Some("==");
        let access = match *self.kids(test) {
            [left, right] if self.name(right) == "NullLiteral" => left,
            [left, right] if self.name(left) == "NullLiteral" => right,
            _ => return None,
        };
        let name = self.text_of(access, "Name").filter(|_| compares)?;
        self.names_own(access, &name).then_some((name, then))
    }

    /// The node names the field `name` of the object itself.
    fn names_own(&self, access: u32, name: &str) -> bool {
        matches!(self.name(access), "VariableAccess" | "FieldAccess")
            && self.text_of(access, "Name").as_deref() == Some(name)
            && self
                .nearest_unit(access)
                .is_some_and(|unit| self.on_own_object(access, unit, name))
    }
}

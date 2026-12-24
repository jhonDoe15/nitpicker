//! Error Prone's `Reachability`: whether a statement can complete normally (JLS 14.22), with `System.exit` as an
//! exception.
use crate::engine::nodes::java_kinds::Tag;
use super::Context;
use super::call_match::static_on_class;
use super::consts::{Const, constant};
use crate::engine::source::{parent, walk};
use crate::java::types::completion::{self, Facts, target};
pub use crate::java::types::completion::{case_statements, cases, is_rule, rule_body};
use std::collections::HashSet;
use tree_sitter::Node;


/// Whether a statement can complete normally.
pub fn can_complete_normally(context: &Context, statement: Node) -> bool {
    completion::completes(context, statement)
}

/// Whether a case can fall through to the next one: a rule never does.
pub fn can_fall_through(context: &Context, case: Node) -> bool {
    if case.kind() == "switch_rule" {
        return false;
    }
    case_statements(case).last().is_none_or(|last| can_complete_normally(context, *last))
}

/// Where javac's case tree ends: its last statement, its rule body, or its label.
pub fn case_end(case: Node) -> usize {
    case.end_byte()
}

/// `SwitchUtils.hasContinueOutOfTree`: a `continue` inside the switch whose loop encloses the switch.
pub fn continues_out_of(context: &Context, switch: Node) -> bool {
    let mut enclosing = HashSet::new();
    let mut above = parent(switch);
    while let Some(node) = above {
        enclosing.insert(node.id());
        above = parent(node);
    }
    let mut found = false;
    walk(switch, |node| {
        found |= node.kind() == "continue_statement" && target(context, node, true).is_some_and(|loop_id| enclosing.contains(&loop_id));
    });
    found
}

/// Whether a `switch` is a statement and not an expression.
pub fn is_statement_switch(switch: Node) -> bool {
    switch.tag() == "switch_expression" && super::switches::is_statement(switch)
}

/// `ASTHelpers.isSwitchDefault`: `default`, or `case null, default`.
pub fn is_default(context: &Context, case: Node) -> bool {
    completion::is_default(context, case)
}

impl Facts for Context<'_> {
    fn text(&self, node: Node) -> &str {
        Context::text(self, node)
    }

    fn truth(&self, condition: Node) -> Option<bool> {
        match constant(self, condition) {
            Some(Const::Bool(value)) => Some(value),
            _ => None,
        }
    }

    fn exits(&self, call: Node) -> bool {
        static_on_class(self, call, "java.lang.System", &["exit"])
    }

    /// Error Prone does not count such a `break`.
    fn leaves_label(&self) -> bool {
        false
    }
}

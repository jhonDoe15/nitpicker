//! Where the variable a pattern binds is in scope (JLS 6.3.1, 6.3.2): there it hides a field of the same name.
use super::{Resolver, endless, leaves, unwrap};
use crate::engine::source::{children, named_children, parent};
use crate::java::fields::Fields;
use crate::java::types::model::Type;
use tree_sitter::Node;

const BODIES: &[&str] = &["lambda_expression", "class_body", "enum_body", "interface_body", "annotation_type_body"];

impl Resolver<'_> {
    /// The type of the pattern variable `name` that hides a field of the class at `class` at a usage: nothing when
    /// no such variable is in scope there, and no type inside when the engine does not know it.
    pub(super) fn pattern_over_field(&self, usage: Node, name: &str, class: Node) -> Option<Option<Type>> {
        if !self.pattern_named_before(usage, name) {
            return None;
        }
        let mut inner = usage;
        while inner.id() != class.id() {
            let holder = parent(inner)?;
            if let Some(pattern) = self.bound_in(holder, inner, name) {
                return Some(self.pattern_type(pattern, name));
            }
            inner = holder;
        }
        None
    }

    fn pattern_type(&self, pattern: Node, name: &str) -> Option<Type> {
        let (_, listed) = self.patterns_around(pattern)?;
        listed.iter().find(|(start, known, _)| *start == pattern.start_byte() && known == name).and_then(|(_, _, kind)| kind.clone())
    }

    /// The pattern that binds `name` for the part `inner` of `holder`.
    fn bound_in<'t>(&self, holder: Node<'t>, inner: Node<'t>, name: &str) -> Option<Node<'t>> {
        let at = |field: &'static str| holder.field(field) == Some(inner);
        let tested = |truth: bool| self.bound_when(holder.field("condition")?, truth, name);
        match holder.kind() {
            "binary_expression" if at("right") => {
                let operator = self.file.text_of(holder.field("operator")?);
                matches!(operator, "&&" | "||").then(|| self.bound_when(holder.field("left")?, operator == "&&", name)).flatten()
            }
            "ternary_expression" | "if_statement" if at("consequence") => tested(true),
            "ternary_expression" | "if_statement" if at("alternative") => tested(false),
            "while_statement" if at("body") => tested(true),
            "for_statement" if at("body") || holder.children_by_field_name("update", &mut holder.walk()).any(|update| update == inner) => tested(true),
            "switch_label" if inner.kind() == "guard" => self.bound_by(holder, inner.start_byte(), name),
            "switch_rule" if inner.kind() != "switch_label" => self.labelled(holder, name),
            "switch_block_statement_group" if inner.kind() != "switch_label" => self.bound_before(holder, inner, name).or_else(|| self.labelled(holder, name)),
            "block" | "constructor_body" => self.bound_before(holder, inner, name),
            _ => None,
        }
    }

    fn labelled<'t>(&self, holder: Node<'t>, name: &str) -> Option<Node<'t>> {
        children(holder).into_iter().filter(|part| part.kind() == "switch_label").find_map(|label| {
            let guard = children(label).into_iter().find(|part| part.kind() == "guard").and_then(|guard| named_children(guard).last().copied());
            self.bound_by(label, label.end_byte(), name).or_else(|| self.bound_when(guard?, true, name))
        })
    }

    /// The pattern a statement before `inner` in the same block binds for the statements after it.
    fn bound_before<'t>(&self, block: Node<'t>, inner: Node<'t>, name: &str) -> Option<Node<'t>> {
        let before = children(block).into_iter().take_while(|part| part.id() != inner.id());
        before.filter_map(|statement| self.bound_after(statement, name)).last()
    }

    fn bound_after<'t>(&self, statement: Node<'t>, name: &str) -> Option<Node<'t>> {
        let condition = || statement.field("condition");
        match statement.kind() {
            "if_statement" => {
                let then = self.completes(statement.field("consequence")?);
                let otherwise = statement.field("alternative").is_none_or(|part| self.completes(part));
                match (then, otherwise) {
                    (false, true) => self.bound_when(condition()?, false, name),
                    (true, false) => self.bound_when(condition()?, true, name),
                    _ => None,
                }
            }
            "while_statement" | "for_statement" | "do_statement" => {
                (!leaves(statement, false, false)).then(|| self.bound_when(condition()?, false, name)).flatten()
            }
            "labeled_statement" => named_children(statement).last().and_then(|body| self.bound_after(*body, name)),
            _ => None,
        }
    }

    /// The pattern that binds `name` when a condition is `truth`.
    fn bound_when<'t>(&self, condition: Node<'t>, truth: bool, name: &str) -> Option<Node<'t>> {
        let condition = unwrap(condition);
        match condition.kind() {
            "instanceof_expression" if truth => self.bound_by(condition, condition.end_byte(), name),
            "unary_expression" if self.file.text_of(condition.field("operator")?) == "!" => self.bound_when(condition.field("operand")?, !truth, name),
            "binary_expression" => {
                let joined = if truth { "&&" } else { "||" };
                let sides = [condition.field("left")?, condition.field("right")?];
                let holds = self.file.text_of(condition.field("operator")?) == joined;
                holds.then(|| sides.into_iter().find_map(|side| self.bound_when(side, truth, name))).flatten()
            }
            _ => None,
        }
    }

    /// The pattern variable `name` declared by the patterns of an `instanceof` or a case label, before `end`.
    fn bound_by<'t>(&self, holder: Node<'t>, end: usize, name: &str) -> Option<Node<'t>> {
        let tested = holder.field("left").map(|left| left.id());
        let mut pending = vec![holder];
        while let Some(node) = pending.pop() {
            if bound_name(node).is_some_and(|written| written.start_byte() < end && self.file.text_of(written) == name) {
                return Some(node);
            }
            pending.extend(children(node).into_iter().filter(|part| Some(part.id()) != tested && part.kind() != "guard"));
        }
        None
    }

    /// Whether a statement can complete normally (JLS 14.22), which decides what its condition binds after it.
    fn completes(&self, statement: Node) -> bool {
        let body = || statement.field("body").is_none_or(|body| self.completes(body));
        match statement.kind() {
            "return_statement" | "throw_statement" | "break_statement" | "continue_statement" | "yield_statement" => false,
            "block" => children(statement).into_iter().all(|part| self.completes(part)),
            "if_statement" => match (statement.field("consequence"), statement.field("alternative")) {
                (Some(then), Some(otherwise)) => self.completes(then) || self.completes(otherwise),
                _ => true,
            },
            "while_statement" | "for_statement" | "do_statement" => !endless(statement),
            "labeled_statement" => {
                let label = statement.named_child(0).map(|label| self.file.text_of(label));
                named_children(statement).last().is_none_or(|body| self.completes(*body) || self.breaks_to(*body, label))
            }
            "synchronized_statement" => body(),
            "try_statement" | "try_with_resources_statement" => {
                let parts = children(statement);
                let caught = parts.iter().filter(|part| part.kind() == "catch_clause").any(|clause| clause.field("body").is_none_or(|body| self.completes(body)));
                let finally = parts.iter().find(|part| part.kind() == "finally_clause").and_then(|clause| children(*clause).into_iter().find(|part| part.kind() == "block"));
                (body() || caught) && finally.is_none_or(|finally| self.completes(finally))
            }
            _ => true,
        }
    }

    fn breaks_to(&self, node: Node, label: Option<&str>) -> bool {
        children(node).into_iter().any(|part| match part.kind() {
            "break_statement" => part.named_child(0).is_some_and(|name| Some(self.file.text_of(name)) == label),
            kind if BODIES.contains(&kind) => false,
            _ => self.breaks_to(part, label),
        })
    }
}

/// The name a pattern node binds.
fn bound_name(node: Node) -> Option<Node> {
    match node.kind() {
        "instanceof_expression" => node.field("name"),
        "type_pattern" | "record_pattern_component" => {
            named_children(node).into_iter().rfind(|part| !part.kind().ends_with("comment")).filter(|part| part.kind() == "identifier")
        }
        _ => None,
    }
}

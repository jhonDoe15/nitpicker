//! Where the variable a pattern binds is in scope (JLS 6.3.1, 6.3.2): there it hides a field of the same name.
use super::{Resolver, leaves, unwrap};
use crate::engine::source::{SourceFile, children, named_children, parent, walk};
use crate::java::fields::Fields;
use crate::java::types::completion::{Facts, completes};
use crate::java::types::model::Type;
use std::collections::HashMap;
use std::rc::Rc;
use tree_sitter::Node;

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
                return Some(self.pattern_type(inner, pattern, name));
            }
            inner = holder;
        }
        None
    }

    /// The type of the pattern variable whose pattern starts at `pattern`, in the method around a node.
    fn pattern_type(&self, node: Node, pattern: usize, name: &str) -> Option<Type> {
        let (_, listed) = self.patterns_around(node)?;
        listed
            .iter()
            .find(|(start, known, _)| *start == pattern && known == name)
            .and_then(|(_, _, kind)| kind.clone())
    }

    /// Where the pattern starts that binds `name` for the part `inner` of `holder`.
    fn bound_in(&self, holder: Node, inner: Node, name: &str) -> Option<usize> {
        let at = |field: &'static str| holder.field(field) == Some(inner);
        let tested = |truth: bool| self.bound_when(holder.field("condition")?, truth, name);
        match holder.kind() {
            "binary_expression" if at("right") => {
                let operator = self.file.text_of(holder.field("operator")?);
                matches!(operator, "&&" | "||")
                    .then(|| self.bound_when(holder.field("left")?, operator == "&&", name))
                    .flatten()
            }
            "ternary_expression" | "if_statement" if at("consequence") => tested(true),
            "ternary_expression" | "if_statement" if at("alternative") => tested(false),
            "while_statement" if at("body") => tested(true),
            "for_statement"
                if at("body")
                    || holder
                        .children_by_field_name("update", &mut holder.walk())
                        .any(|update| update == inner) =>
            {
                tested(true)
            }
            "switch_label" if inner.kind() == "guard" => self.bound_by(holder, inner.start_byte(), name),
            "switch_rule" if inner.kind() != "switch_label" => self.labelled(holder, name),
            "switch_block_statement_group" if inner.kind() != "switch_label" => self
                .bound_before(holder, inner, name)
                .or_else(|| self.labelled(holder, name)),
            "block" | "constructor_body" => self.bound_before(holder, inner, name),
            _ => None,
        }
    }

    fn labelled(&self, holder: Node, name: &str) -> Option<usize> {
        children(holder)
            .into_iter()
            .filter(|part| part.kind() == "switch_label")
            .find_map(|label| {
                let guard = children(label)
                    .into_iter()
                    .find(|part| part.kind() == "guard")
                    .and_then(|guard| named_children(guard).last().copied());
                self.bound_by(label, label.end_byte(), name)
                    .or_else(|| self.bound_when(guard?, true, name))
            })
    }

    /// The pattern a statement before `inner` in the same block binds for the statements after it.
    fn bound_before(&self, block: Node, inner: Node, name: &str) -> Option<usize> {
        let key = (block.id(), name.to_string());
        let known = self.bound.borrow().get(&key).cloned();
        let bound = known.unwrap_or_else(|| {
            let statements = children(block).into_iter();
            let found =
                statements.filter_map(|statement| Some((statement.start_byte(), self.bound_after(statement, name)?)));
            let found = Rc::new(found.collect::<Vec<_>>());
            self.bound.borrow_mut().insert(key, found.clone());
            found
        });
        let before = bound.partition_point(|(statement, _)| *statement < inner.start_byte());
        bound[..before].last().map(|(_, pattern)| *pattern)
    }

    fn bound_after(&self, statement: Node, name: &str) -> Option<usize> {
        let condition = || statement.field("condition");
        match statement.kind() {
            "if_statement" => {
                let then = completes(self, statement.field("consequence")?);
                let otherwise = statement.field("alternative").is_none_or(|part| completes(self, part));
                match (then, otherwise) {
                    (false, true) => self.bound_when(condition()?, false, name),
                    (true, false) => self.bound_when(condition()?, true, name),
                    _ => None,
                }
            }
            "while_statement" | "for_statement" | "do_statement" => (!leaves(statement, false, false))
                .then(|| self.bound_when(condition()?, false, name))
                .flatten(),
            "labeled_statement" => named_children(statement)
                .last()
                .and_then(|body| self.bound_after(*body, name)),
            _ => None,
        }
    }

    /// The pattern that binds `name` when a condition is `truth`.
    fn bound_when(&self, condition: Node, truth: bool, name: &str) -> Option<usize> {
        let condition = unwrap(condition);
        match condition.kind() {
            "instanceof_expression" if truth => self.bound_by(condition, condition.end_byte(), name),
            "unary_expression" if self.file.text_of(condition.field("operator")?) == "!" => {
                self.bound_when(condition.field("operand")?, !truth, name)
            }
            "binary_expression" => {
                let joined = if truth { "&&" } else { "||" };
                let sides = [condition.field("left")?, condition.field("right")?];
                let holds = self.file.text_of(condition.field("operator")?) == joined;
                holds
                    .then(|| sides.into_iter().find_map(|side| self.bound_when(side, truth, name)))
                    .flatten()
            }
            _ => None,
        }
    }

    /// The pattern variable `name` declared by the patterns of an `instanceof` or a case label, before `end`.
    fn bound_by(&self, holder: Node, end: usize, name: &str) -> Option<usize> {
        let tested = holder.field("left").map(|left| left.id());
        let mut pending = vec![holder];
        while let Some(node) = pending.pop() {
            if bound_name(node).is_some_and(|written| written.start_byte() < end && self.file.text_of(written) == name)
            {
                return Some(node.start_byte());
            }
            pending.extend(
                children(node)
                    .into_iter()
                    .filter(|part| Some(part.id()) != tested && part.kind() != "guard"),
            );
        }
        None
    }
}

impl Facts for Resolver<'_> {
    fn text(&self, node: Node) -> &str {
        self.file.text_of(node)
    }

    fn truth(&self, condition: Node) -> Option<bool> {
        match unwrap(condition).kind() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    fn exits(&self, _: Node) -> bool {
        false
    }

    fn leaves_label(&self) -> bool {
        true
    }
}

const SCOPES: [&str; 5] = [
    "method_declaration",
    "constructor_declaration",
    "class_body",
    "enum_body",
    "program",
];
const PATTERNS: [&str; 3] = ["instanceof_expression", "type_pattern", "record_pattern_component"];

#[cfg(test)]
thread_local! {
    /// How many times this thread searched a file for its patterns.
    pub static SEARCHED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The pattern nodes whose nearest scope is `scope`, in the order of the text. One walk per file finds them for all
/// scopes, and a file that writes neither `instanceof` nor `case` has none.
pub(super) fn sites<'t>(file: &SourceFile, scope: Node<'t>) -> Vec<Node<'t>> {
    let by_scope = file.patterns.get_or_init(|| {
        #[cfg(test)]
        SEARCHED.with(|searched| searched.set(searched.get() + 1));
        let mut found: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        if !file.text.contains("instanceof") && !file.text.contains("case") {
            return found;
        }
        walk(file.tree.root_node(), |node| {
            if !PATTERNS.contains(&node.kind()) {
                return;
            }
            let holder = std::iter::successors(parent(node), |above| parent(*above))
                .find(|above| SCOPES.contains(&above.kind()));
            if let Some(holder) = holder {
                found
                    .entry(holder.id())
                    .or_default()
                    .push((node.start_byte(), node.end_byte()));
            }
        });
        found
    });
    let at = |&(start, end): &(usize, usize)| {
        let mut node = scope.descendant_for_byte_range(start, end);
        while let Some(found) = node.filter(|found| !PATTERNS.contains(&found.kind())) {
            node = parent(found);
        }
        node
    };
    by_scope.get(&scope.id()).into_iter().flatten().filter_map(at).collect()
}

/// The name a pattern node binds.
fn bound_name(node: Node) -> Option<Node> {
    match node.kind() {
        "instanceof_expression" => node.field("name"),
        "type_pattern" | "record_pattern_component" => named_children(node)
            .into_iter()
            .rfind(|part| !part.kind().ends_with("comment"))
            .filter(|part| part.kind() == "identifier"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::SEARCHED;
    use crate::java::errorprone::ErrorProne;
    use crate::java::test_run::run;

    #[test]
    fn a_file_is_searched_for_patterns_once() {
        let methods: String = (0..20)
            .map(|at| format!("  String m{at}(Object o) {{\n    if (o instanceof String name) {{\n      return name.trim();\n    }}\n    return name.trim();\n  }}\n"))
            .collect();
        SEARCHED.with(|searched| searched.set(0));
        run(
            "patterns",
            &[(
                "A.java",
                format!("package p;\n\nclass A {{\n  String name;\n{methods}}}\n"),
            )],
            &ErrorProne,
        );
        assert_eq!(SEARCHED.with(|searched| searched.get()), 1);
    }
}

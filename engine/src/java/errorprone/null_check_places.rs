//! RedundantNullCheck: declarations the gate finds beyond plain locals and members of this file.
//! - A record component: javac copies its annotations to the field, the accessor it writes and the canonical
//!   constructor's parameter, each by `@Target` (a `TYPE_USE` one to all three).
//! - A pattern binding a usage is certainly in the scope of: the right of `&&` (or `||`) after an `instanceof` that is
//!   true (or false) there, the branches of `?:`, `if`, `while` and `for`, the patterns of a `case`, and the statements
//!   after an `if` without `else` whose body ends in `return`, `throw`, `break` or `continue`. Elsewhere the gate stays
//!   unsure.
//! - A declaration of another source file of the run: that file is read again and asked the same question.
use super::null_check_annotations::element_bit;
use super::null_check_gate::Gate;
use crate::engine::request::cache::for_request;
use crate::engine::source::{SourceFile, children, named_children, parent, walk};
use crate::java::types::model::{Method, target};
use crate::java::types::scope::FileScope;
use std::cell::RefCell;
use std::rc::Rc;
use tree_sitter::Node;

/// Files of other classes read again, newest last.
const KEPT: usize = 16;

thread_local! {
    static PARSED: RefCell<crate::engine::request::cache::Kept<Vec<(String, Rc<(SourceFile, FileScope)>)>>> = const { RefCell::new(crate::engine::request::cache::Kept::new()) };
}

/// Another source file of the run numbered `run`, read once per thread and run.
pub(super) fn parsed(run: u64, path: &str) -> Option<Rc<(SourceFile, FileScope)>> {
    let kept = PARSED.with(|kept| {
        for_request(kept, run)
            .iter()
            .find(|(known, _)| known == path)
            .map(|(_, parsed)| parsed.clone())
    });
    if kept.is_some() {
        return kept;
    }
    let file = crate::engine::runner::parse(&path.into(), &crate::java::Java)?;
    let scope = FileScope::of(&file);
    let parsed = Rc::new((file, scope));
    PARSED.with(|kept| {
        let mut kept = for_request(kept, run);
        if kept.len() >= KEPT {
            kept.remove(0);
        }
        kept.push((path.to_string(), parsed.clone()));
    });
    Some(parsed)
}

/// A statement that cannot complete normally, in the simple shapes: a `return`, `throw`, `break` or `continue`, or a
/// block that ends with one.
fn abrupt(statement: Node) -> bool {
    match statement.kind() {
        "return_statement" | "throw_statement" | "break_statement" | "continue_statement" => true,
        "block" => named_children(statement)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .last()
            .is_some_and(abrupt),
        _ => false,
    }
}

/// Which member of a record a component's annotations are read for.
#[derive(Clone, Copy)]
pub(super) enum Copy {
    Field,
    Accessor,
    Parameter,
}

impl<'a> Gate<'a> {
    /// The answer of another source file of the run for a class it declares: `None` when no other file declares it.
    pub(super) fn elsewhere(&self, class: &str, ask: impl FnOnce(&Gate) -> bool) -> Option<bool> {
        let path = self.sources()?.get(class)?;
        if *path == self.file_path() {
            return None;
        }
        let Some(parsed) = parsed(self.run(), path) else {
            return Some(self.guess());
        };
        let (file, scope) = &*parsed;
        if super::null_argument::has_lexical_escape(file) || file.tree.root_node().has_error() {
            return Some(self.guess());
        }
        let other =
            Gate::new(file, self.index(), scope).with_sources(self.sources().map(|sources| (sources, self.run())));
        let answer = ask(&other);
        if other.was_unsure() {
            self.guess();
        }
        Some(answer)
    }

    /// The component of that name of the record a declaration node of this file is, or sits in.
    pub(super) fn component(&self, record: Node<'a>, name: &str) -> Option<Node<'a>> {
        if record.kind() != "record_declaration" {
            return None;
        }
        let list = record.child_by_field_name("parameters")?;
        named_children(list).into_iter().find(|part| {
            part.kind() == "formal_parameter" && part.child_by_field_name("name").is_some_and(|n| self.text(n) == name)
        })
    }

    /// The answer for a record component read as its field, accessor or canonical constructor parameter; `scope` is
    /// where the null-marked scope is looked for from (the compact constructor for its parameter).
    pub(super) fn component_value(&self, component: Node, copy: Copy, scope: Node) -> bool {
        let element = match copy {
            Copy::Field => target::bit("FIELD"),
            Copy::Accessor => target::bit("METHOD"),
            Copy::Parameter => element_bit(component),
        };
        if let Some(said) = self.annotated_as(component, None, element, true) {
            return said;
        }
        if self.type_variable(component.child_by_field_name("type"), component) {
            return false;
        }
        self.marked_around(scope)
    }

    /// A record's field of that name, from the record's declaration in this file.
    pub(super) fn record_field(&self, declaration: Node<'a>, name: &str) -> Option<bool> {
        let component = self.component(declaration, name)?;
        Some(self.component_value(component, Copy::Field, component))
    }

    /// The accessor javac writes for a record component, when the record does not write it.
    pub(super) fn record_accessor(&self, method: &Method, declaration: Node<'a>) -> Option<bool> {
        if !method.parameters.is_empty() || method.is_static {
            return None;
        }
        let component = self.component(declaration, &method.name)?;
        Some(self.component_value(component, Copy::Accessor, component))
    }

    /// The parameter of a compact constructor that a name stands for, when no local of the constructor has it.
    pub(super) fn compact_parameter(&self, constructor: Node<'a>, name: &str) -> Option<bool> {
        let record = parent(constructor).and_then(parent)?;
        let component = self.component(record, name)?;
        Some(self.component_value(component, Copy::Parameter, constructor))
    }

    /// The pattern binding a usage certainly reads, and whether a class body lies between the two.
    pub(super) fn binding_in_scope(&self, usage: Node<'a>, name: &str) -> Option<(Node<'a>, bool)> {
        let mut crossed = false;
        let mut inner = usage;
        let mut current = parent(usage);
        while let Some(at) = current {
            let found = match at.kind() {
                "binary_expression" if at.child_by_field_name("right") == Some(inner) => {
                    let left = at.child_by_field_name("left")?;
                    match at.child_by_field_name("operator").map(|operator| self.text(operator)) {
                        Some("&&") => self.introduced(left, true, name),
                        Some("||") => self.introduced(left, false, name),
                        _ => None,
                    }
                }
                "ternary_expression" | "if_statement" => {
                    let condition = at.child_by_field_name("condition")?;
                    if at.child_by_field_name("consequence") == Some(inner) {
                        self.introduced(condition, true, name)
                    } else if at.child_by_field_name("alternative") == Some(inner) {
                        self.introduced(condition, false, name)
                    } else {
                        None
                    }
                }
                "while_statement" | "for_statement" => {
                    let condition = at.child_by_field_name("condition");
                    let update = at.kind() == "for_statement" && at.child_by_field_name("update") == Some(inner);
                    let body = at.child_by_field_name("body") == Some(inner) || update;
                    condition
                        .filter(|_| body)
                        .and_then(|condition| self.introduced(condition, true, name))
                }
                "switch_label" | "switch_rule" | "switch_block_statement_group" => {
                    let labels: Vec<Node> = if at.kind() == "switch_label" {
                        vec![at]
                    } else {
                        children(at)
                            .into_iter()
                            .filter(|part| part.kind() == "switch_label" && *part != inner)
                            .collect()
                    };
                    labels.into_iter().find_map(|label| self.pattern_named(label, name))
                }
                "block" | "constructor_body" => {
                    let earlier = children(at)
                        .into_iter()
                        .filter(|part| part.end_byte() <= inner.start_byte() && part.kind() == "if_statement");
                    earlier
                        .filter(|statement| {
                            statement.child_by_field_name("alternative").is_none()
                                && statement.child_by_field_name("consequence").is_some_and(abrupt)
                        })
                        .find_map(|statement| {
                            statement
                                .child_by_field_name("condition")
                                .and_then(|condition| self.introduced(condition, false, name))
                        })
                }
                "class_body" | "enum_body" | "interface_body" | "annotation_type_body" => {
                    crossed = true;
                    None
                }
                _ => None,
            };
            if let Some(found) = found {
                return Some((found, crossed));
            }
            inner = at;
            current = parent(at);
        }
        None
    }

    /// A record component of that name read as a field: the nearest class around the usage is the record.
    pub(super) fn own_record_field(&self, usage: Node<'a>, name: &str) -> Option<bool> {
        let mut current = parent(usage);
        while let Some(at) = current {
            if at.kind() == "class_body" {
                return self.record_field(parent(at)?, name);
            }
            current = parent(at);
        }
        None
    }

    /// A binding of that name the condition introduces when it is `when`.
    fn introduced(&self, condition: Node<'a>, when: bool, name: &str) -> Option<Node<'a>> {
        match condition.kind() {
            "parenthesized_expression" => named_children(condition)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
                .and_then(|inner| self.introduced(inner, when, name)),
            "unary_expression"
                if condition
                    .child_by_field_name("operator")
                    .is_some_and(|operator| self.text(operator) == "!") =>
            {
                self.introduced(condition.child_by_field_name("operand")?, !when, name)
            }
            "binary_expression" => {
                let operator = condition
                    .child_by_field_name("operator")
                    .map(|operator| self.text(operator));
                let wanted = if when { "&&" } else { "||" };
                if operator != Some(wanted) {
                    return None;
                }
                let (left, right) = (
                    condition.child_by_field_name("left")?,
                    condition.child_by_field_name("right")?,
                );
                self.introduced(left, when, name)
                    .or_else(|| self.introduced(right, when, name))
            }
            "instanceof_expression" if when => {
                if condition
                    .child_by_field_name("name")
                    .is_some_and(|binding| self.text(binding) == name)
                {
                    return Some(condition);
                }
                children(condition)
                    .into_iter()
                    .find(|part| matches!(part.kind(), "record_pattern" | "type_pattern"))
                    .and_then(|pattern| self.pattern_named(pattern, name))
            }
            _ => None,
        }
    }

    /// The type pattern or record pattern component inside a node that binds that name.
    fn pattern_named(&self, holder: Node<'a>, name: &str) -> Option<Node<'a>> {
        let mut found = None;
        walk(holder, |node| {
            if found.is_none() && matches!(node.kind(), "type_pattern" | "record_pattern_component") {
                let binding = children(node)
                    .into_iter()
                    .rev()
                    .find(|part| part.kind() == "identifier");
                if binding.is_some_and(|binding| self.text(binding) == name) {
                    found = Some(node);
                }
            }
        });
        found
    }
}

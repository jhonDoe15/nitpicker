//! FindFloatEquality rebuilt from what SpotBugs 4.9.8 reports on test code. An `==` or `!=` that compares as
//! `double` or `float` (two boxed values compare references):
//! - FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER, priority 1, when a side folds to NaN (also through a local);
//! - nothing when a side folds to a whole number or an infinity, both fold to one number, or both sides read one local
//!   or one field of one object (also through locals copied from it);
//! - FE_FLOATING_POINT_EQUALITY priority 1 when a side is floating point arithmetic (`values::math`); else, with a
//!   side folding to another number, priority 3 when the other side holds a parameter as passed
//!   (`values::parameter_like`) and 2 otherwise; else priority 3. A side javac converts to the compared type (`int`
//!   to `double`, `float` to `double`) is neither arithmetic nor a parameter.
//!
//! A field not `public` counts as arithmetic when any class of the run stores arithmetic in it, so findings wait for
//! the whole run. Each pattern once per method, the best priority, of equal ones the first; the line is javac's.
mod parameters;
mod values;

use super::idioms::compiled;
use super::taint::lines;
use super::{Context, place};
use crate::engine::finding::Finding;
use crate::engine::source::walk;
use crate::java::types::model::Type;
use crate::java::types::scope::TYPE_DECLARATIONS;
use parameters::Stores;
use std::collections::HashSet;
use std::sync::Mutex;
use tree_sitter::Node;
use values::{Folded, Key, Math};

pub const EQUALITY: &str = "FE_FLOATING_POINT_EQUALITY";
pub const NOT_A_NUMBER: &str = "FE_TEST_IF_EQUAL_TO_NOT_A_NUMBER";
pub const PATTERNS: &[&str] = &[EQUALITY, NOT_A_NUMBER];

/// One comparison waiting for the fields of the run: its priority, and 1 when one of the fields holds arithmetic.
struct Candidate {
    finding: Finding,
    priority: u8,
    fields: Vec<Key>,
}

#[derive(Default)]
pub struct Floats {
    math: Mutex<HashSet<Key>>,
    waiting: Mutex<Vec<Vec<Candidate>>>,
}

impl Floats {
    pub fn settle(&self, out: &mut Vec<Finding>) {
        let math = self.math.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let waiting = std::mem::take(&mut *self.waiting.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        for method in waiting {
            let judged = method.into_iter().map(|candidate| {
                let priority = if candidate.fields.iter().any(|key| math.contains(key)) {
                    1
                } else {
                    candidate.priority
                };
                (priority, candidate.finding)
            });
            let best = judged.fold(None::<(u8, Finding)>, |best, (priority, finding)| match best {
                Some((kept, _)) if kept <= priority => best,
                _ => Some((priority, finding)),
            });
            if let Some((priority, finding)) = best.filter(|(priority, _)| *priority <= 2) {
                out.push(Finding {
                    priority: Some(priority),
                    ..finding
                });
            }
        }
    }
}

/// The two sides of a comparison that compares as `double` or `float`, each with whether it has that type before
/// javac converts it. `==` and `!=` are always candidates; `<`, `>`, `<=` and `>=` only matter against a NaN constant.
fn sides<'t>(context: &Context, compare: Node<'t>) -> Option<((Node<'t>, bool), (Node<'t>, bool))> {
    let operator = compare
        .child_by_field_name("operator")
        .map(|operator| context.text(operator))?;
    if !matches!(operator, "==" | "!=" | "<" | ">" | "<=" | ">=") {
        return None;
    }
    let (left, right) = (
        compare.child_by_field_name("left")?,
        compare.child_by_field_name("right")?,
    );
    let (one, two) = (context.resolver.type_of(left)?, context.resolver.type_of(right)?);
    if !matches!(one, Type::Primitive(_)) && !matches!(two, Type::Primitive(_)) {
        return None;
    }
    let (one, two) = (values::numeric(&one)?, values::numeric(&two)?);
    let compared = if one == "double" || two == "double" {
        "double"
    } else if one == "float" || two == "float" {
        "float"
    } else {
        return None;
    };
    Some(((left, one == compared), (right, two == compared)))
}

/// Notes the fields of a file that get arithmetic stored in them.
fn note_math(context: &Context, floats: &Floats) {
    let mut found = Vec::new();
    walk(context.file.tree.root_node(), |node| {
        let target = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            "update_expression" => crate::engine::source::named_children(node).into_iter().next(),
            "variable_declarator"
                if crate::engine::source::parent(node).is_some_and(|holder| holder.kind() == "field_declaration") =>
            {
                Some(node)
            }
            _ => None,
        };
        let Some(target) = target else { return };
        let key = if node.kind() == "variable_declarator" {
            let class = crate::java::types::scope::enclosing_types(context.resolver.scope, node)
                .into_iter()
                .next();
            class
                .zip(node.child_by_field_name("name"))
                .map(|(class, name)| (class, context.text(name).to_string()))
        } else {
            super::fields::field_key(context, crate::java::types::expr::unwrap(target))
        };
        if let Some(key) = key.filter(|_| values::writes_math(context, node)) {
            found.push(key);
        }
    });
    floats
        .math
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .extend(found);
}

pub fn floats<'a>(context: &Context<'a>, declared: &[Node<'a>], floats: &Floats) {
    if !context.wants(PATTERNS) {
        return;
    }
    note_math(context, floats);
    let stores = Stores::new();
    let mut waiting = Vec::new();
    for class in declared {
        let named = TYPE_DECLARATIONS.contains(&class.kind())
            || matches!(class.kind(), "object_creation_expression" | "enum_constant");
        let Some(own) = context.resolver.scope.names.get(&class.id()).cloned().filter(|_| named) else {
            continue;
        };
        for method in compiled(context, &own, *class) {
            let mut comparisons = Comparisons {
                context,
                stores: &stores,
                label: &method.label,
                doomed: false,
            };
            let compares = method.nodes.iter().filter(|node| node.kind() == "binary_expression");
            let candidates: Vec<Candidate> = compares.filter_map(|node| comparisons.candidate(*node)).collect();
            if !candidates.is_empty() {
                waiting.push(candidates);
            }
        }
    }
    floats
        .waiting
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .extend(waiting);
}

/// The comparisons of one method.
struct Comparisons<'c, 'a> {
    context: &'c Context<'a>,
    stores: &'c Stores<'a>,
    label: &'c str,
    /// A comparison with NaN was reported.
    doomed: bool,
}

impl<'a> Comparisons<'_, 'a> {
    fn candidate(&mut self, compare: Node<'a>) -> Option<Candidate> {
        let context = self.context;
        let (left, right) = sides(context, compare)?;
        let folded = (values::constant(context, left.0), values::constant(context, right.0));
        if matches!(folded, (Some(Folded::NotANumber), _) | (_, Some(Folded::NotANumber))) {
            self.report_doomed(compare);
            return None;
        }
        let is_whole = matches!(folded, (Some(Folded::Integral), _) | (_, Some(Folded::Integral)));
        if is_whole || !is_equality(context, compare) || is_same(context, left.0, right.0) {
            return None;
        }
        let (priority, fields) = self.judged(&folded, left, right);
        let finding = context.finding_listed(
            EQUALITY,
            compare,
            lines::after(context, compare),
            format!("Test for floating point equality in {}", self.label),
            place::function(self.label),
            vec![self.label.to_string()],
        )?;
        Some(Candidate {
            finding,
            priority,
            fields,
        })
    }

    fn report_doomed(&mut self, compare: Node) {
        if std::mem::replace(&mut self.doomed, true) {
            return;
        }
        self.context.report_listed(
            NOT_A_NUMBER,
            compare,
            lines::after(self.context, compare),
            format!("Doomed test for equality to NaN in {}", self.label),
            place::function(self.label),
            1,
            vec![self.label.to_string()],
        );
    }

    /// The priority of a comparison, and the fields it depends on whether that is right.
    fn judged(
        &self,
        folded: &(Option<Folded>, Option<Folded>),
        left: (Node<'a>, bool),
        right: (Node<'a>, bool),
    ) -> (u8, Vec<Key>) {
        let math = |(side, kept)| {
            if kept {
                values::math(self.context, side, 0)
            } else {
                Math::No
            }
        };
        match math(left).or_math(math(right)) {
            Math::Yes => (1, Vec::new()),
            Math::No => (self.priority(folded, left, right), Vec::new()),
            Math::Fields(fields) => (self.priority(folded, left, right), fields),
        }
    }

    /// The priority of a comparison without arithmetic.
    fn priority(
        &self,
        folded: &(Option<Folded>, Option<Folded>),
        left: (Node<'a>, bool),
        right: (Node<'a>, bool),
    ) -> u8 {
        let (other, kept) = match folded {
            (Some(Folded::Other), _) => right,
            (_, Some(Folded::Other)) => left,
            _ => return 3,
        };
        if kept && self.stores.parameter_like(self.context, other, 0) {
            3
        } else {
            2
        }
    }
}

fn is_equality(context: &Context, compare: Node) -> bool {
    compare
        .child_by_field_name("operator")
        .is_some_and(|operator| matches!(context.text(operator), "==" | "!="))
}

fn is_same(context: &Context, left: Node, right: Node) -> bool {
    values::same_constant(context, left, right) || values::same(context, left, right)
}

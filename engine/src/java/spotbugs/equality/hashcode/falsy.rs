//! `equals(Object)` bodies SpotBugs reads as always returning false, as javac lays out their code: no conditional
//! jump and no `goto` before the first `ireturn`, which returns `iconst_0`, and `iconst_0` right before every later
//! `ireturn`. A `switch` and an exception handler are not jumps; javac drops a test it can fold, the code that makes
//! dead, and a `goto` to the next instruction out of a loop or a label.
//!
//! `constants` follows the same code on past the first `return`, for every constant returned before the first jump.
use super::super::super::{Context, folds};
use crate::engine::source::named_children;
use crate::java::helpers::has_modifier;
use crate::java::types::expr::unwrap;
use crate::java::types::scope::TYPE_DECLARATIONS;
use std::cell::RefCell;
use tree_sitter::Node;

/// How code up to the first `return` ends: it goes on to the next statement, reaches that `return`, throws, or
/// breaks out of the statement with the label (none for the nearest loop or `switch`).
#[derive(Clone, Copy, PartialEq)]
enum End<'t> {
    Falls,
    Returns,
    Throws,
    Breaks(Option<Node<'t>>),
}

struct Walk<'c, 'a, 't> {
    context: &'c Context<'a>,
    body: Node<'t>,
    /// The constants returned so far with their lines, when the walk goes on past the first `return`.
    seen: Option<&'c RefCell<Vec<(usize, bool)>>>,
}

fn listed(node: Node) -> Vec<Node> {
    let kept = |part: &Node| !part.kind().ends_with("comment") && part.kind() != ";";
    named_children(node).into_iter().filter(kept).collect()
}

fn own_code(part: &Node) -> bool {
    !matches!(part.kind(), "lambda_expression" | "class_body") && !TYPE_DECLARATIONS.contains(&part.kind())
}

impl<'t> Walk<'_, '_, 't> {
    fn fixed(&self, node: Option<Node>) -> Option<bool> {
        folds::fixed(self.context, node)
    }

    fn sequence(&self, statements: &[Node<'t>]) -> Option<End<'t>> {
        for statement in statements {
            let end = self.statement(*statement)?;
            if end != End::Falls {
                return Some(end);
            }
        }
        Some(End::Falls)
    }

    fn statement(&self, node: Node<'t>) -> Option<End<'t>> {
        let field = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "block" => self.sequence(&listed(node)),
            "labeled_statement" => {
                let parts = listed(node);
                let label = self.context.text(*parts.first()?);
                match self.statement(*parts.last()?)? {
                    End::Breaks(Some(target)) if self.context.text(target) == label => Some(End::Falls),
                    end => Some(end),
                }
            }
            "expression_statement" | "local_variable_declaration" => self.clean(node).then_some(End::Falls),
            "throw_statement" => self.clean(node).then_some(End::Throws),
            "break_statement" => Some(End::Breaks(listed(node).first().copied())),
            "yield_statement" => self.clean(node).then_some(End::Breaks(None)),
            "return_statement" => self.returned(node, *listed(node).first()?).then_some(End::Returns),
            "if_statement" => {
                if self.fixed(field("condition"))? {
                    self.statement(field("consequence")?)
                } else {
                    field("alternative").map_or(Some(End::Falls), |other| self.statement(other))
                }
            }
            "while_statement" => self
                .fixed(field("condition"))
                .filter(|value| *value)
                .and_then(|_| self.endless(field("body")?)),
            "for_statement" => {
                let starts = node
                    .children_by_field_name("init", &mut node.walk())
                    .all(|part| self.clean(part));
                let endless = field("condition").is_none_or(|condition| self.fixed(Some(condition)) == Some(true));
                (starts && endless).then(|| self.endless(field("body")?)).flatten()
            }
            "do_statement" if self.fixed(field("condition")) == Some(false) => match self.statement(field("body")?)? {
                End::Breaks(None) => Some(End::Falls),
                end => Some(end),
            },
            "switch_expression" => self.switch(node),
            "try_statement" => self.attempt(node),
            kind if !own_code(&node) || kind == "local_class_declaration" => Some(End::Falls),
            _ => None,
        }
    }

    /// Whether the walk goes on to a `return` of the value.
    fn returned(&self, statement: Node, value: Node<'t>) -> bool {
        let Some(seen) = self.seen else {
            return self.falsy(value);
        };
        match self.literal(value) {
            Some(constant) => seen.borrow_mut().push((statement.start_position().row + 1, constant)),
            None => return self.clean(value),
        }
        true
    }

    /// A loop javac never tests: it must return or break out, or it jumps back.
    fn endless(&self, body: Node<'t>) -> Option<End<'t>> {
        match self.statement(body)? {
            End::Falls => None,
            End::Breaks(None) => Some(End::Falls),
            end => Some(end),
        }
    }

    fn arms(node: Node<'t>) -> Vec<Node<'t>> {
        node.child_by_field_name("body").map_or_default(listed)
    }

    fn plain_labels(&self, arm: Node) -> bool {
        let plain = |value: &Node| match value.kind() {
            "guard" | "string_literal" => false,
            "null_literal" => self.seen.is_some(),
            "pattern" => self.seen.is_some() && !self.narrows(*value),
            _ => true,
        };
        listed(arm)
            .into_iter()
            .filter(|part| part.kind() == "switch_label")
            .all(|label| listed(label).iter().all(plain))
    }

    /// Whether a pattern tests the type of a component of a record, which jumps.
    fn narrows(&self, pattern: Node) -> bool {
        let tests = |part: &Node| {
            let Some(written) = part.named_child(0) else {
                return false;
            };
            let primitive = matches!(written.kind(), "integral_type" | "floating_point_type" | "boolean_type");
            let total = primitive || matches!(self.context.text(written), "var" | "Object" | "_");
            part.kind() == "record_pattern_component" && !total
        };
        named_children(pattern)
            .into_iter()
            .any(|part| tests(&part) || self.narrows(part))
    }

    fn arm_body(arm: Node<'t>) -> Vec<Node<'t>> {
        listed(arm)
            .into_iter()
            .filter(|part| part.kind() != "switch_label")
            .collect()
    }

    /// A `switch` statement: a case that breaks out of it, or a rule that goes on, jumps to its end.
    fn switch(&self, node: Node<'t>) -> Option<End<'t>> {
        let arms = Self::arms(node);
        let condition = node
            .child_by_field_name("condition")
            .is_some_and(|condition| self.clean(condition));
        if !condition || !arms.iter().all(|arm| self.plain_labels(*arm)) {
            return None;
        }
        if self.seen.is_some() {
            return self.every_arm(&arms);
        }
        for (place, arm) in arms.iter().enumerate() {
            match self.sequence(&Self::arm_body(*arm))? {
                End::Breaks(None) => return None,
                End::Falls if arm.kind() == "switch_rule" && place + 1 < arms.len() => return None,
                End::Falls | End::Throws => {}
                end => return Some(end),
            }
        }
        Some(End::Falls)
    }

    /// All arms of a `switch` statement: only the last one leaves it without a `goto`.
    fn every_arm(&self, arms: &[Node<'t>]) -> Option<End<'t>> {
        let defaults = |arm: &Node| {
            listed(*arm)
                .into_iter()
                .filter(|part| part.kind() == "switch_label")
                .any(|label| self.context.text(label).starts_with("default"))
        };
        let mut goes = !arms.iter().any(defaults);
        for (place, arm) in arms.iter().enumerate() {
            let last = place + 1 == arms.len();
            match self.sequence(&Self::arm_body(*arm))? {
                End::Falls | End::Breaks(None) if last => goes = true,
                End::Falls if arm.kind() != "switch_rule" => {}
                End::Returns | End::Throws => {}
                _ => return None,
            }
        }
        Some(if goes { End::Falls } else { End::Returns })
    }

    /// A `try` statement: a `finally` keeps the returned value in a local, and code that leaves the `try` block
    /// jumps over the handlers; the handlers come after the first `return`.
    fn attempt(&self, node: Node<'t>) -> Option<End<'t>> {
        let parts = listed(node);
        let finished = parts.iter().find(|part| part.kind() == "finally_clause");
        if finished.is_some_and(|clause| listed(*clause).first().is_some_and(|block| !listed(*block).is_empty())) {
            return None;
        }
        let handlers: Vec<_> = parts.iter().filter(|part| part.kind() == "catch_clause").collect();
        let handled = !handlers.is_empty();
        match self.statement(node.child_by_field_name("body")?)? {
            End::Returns | End::Throws if handled && self.seen.is_some() => {
                let mut end = End::Returns;
                for (place, handler) in handlers.iter().enumerate() {
                    end = self.statement(handler.child_by_field_name("body")?)?;
                    if place + 1 < handlers.len() && !matches!(end, End::Returns | End::Throws) {
                        return None;
                    }
                }
                Some(end)
            }
            End::Returns => Some(End::Returns),
            end if !handled => Some(end),
            _ => None,
        }
    }

    /// Whether javac compiles an expression or a simple statement without a jump.
    fn clean(&self, node: Node<'t>) -> bool {
        let kind = node.kind();
        if tests(self.context, node) {
            return self.fixed(Some(node)).is_some();
        }
        match kind {
            "ternary_expression" => {
                let Some(value) = self.fixed(node.child_by_field_name("condition")) else {
                    return false;
                };
                node.child_by_field_name(if value { "consequence" } else { "alternative" })
                    .is_some_and(|arm| self.clean(arm))
            }
            "instanceof_expression" => {
                node.child_by_field_name("name").is_none() && node.child_by_field_name("pattern").is_none()
            }
            "switch_expression" => {
                let arms = Self::arms(node);
                let condition = node
                    .child_by_field_name("condition")
                    .is_some_and(|condition| self.clean(condition));
                condition
                    && arms.len() == 1
                    && self.plain_labels(arms[0])
                    && self.sequence(&Self::arm_body(arms[0])).is_some()
            }
            _ if !own_code(&node) => true,
            _ => named_children(node).into_iter().all(|part| self.clean(part)),
        }
    }

    /// The constant javac pushes for the value with a single instruction.
    fn literal(&self, value: Node<'t>) -> Option<bool> {
        let value = unwrap(value);
        match value.kind() {
            "cast_expression" => {
                let kind = value.child_by_field_name("type")?;
                (self.context.text(kind) == "boolean")
                    .then(|| self.literal(value.child_by_field_name("value")?))
                    .flatten()
            }
            "ternary_expression" => {
                let chosen = self.fixed(value.child_by_field_name("condition"))?;
                self.literal(value.child_by_field_name(if chosen { "consequence" } else { "alternative" })?)
            }
            "switch_expression" => {
                let [only] = Self::arms(value)[..] else { return None };
                let clean = self.plain_labels(only) && self.clean(value.child_by_field_name("condition")?);
                let yielded = Self::arm_body(only)
                    .into_iter()
                    .find(|part| part.kind() == "expression_statement")?;
                clean.then(|| self.literal(*listed(yielded).first()?)).flatten()
            }
            "identifier" => self
                .constant(self.context.text(value))
                .or_else(|| self.fixed(Some(value))),
            _ => self.fixed(Some(value)),
        }
    }

    fn falsy(&self, value: Node<'t>) -> bool {
        self.literal(value) == Some(false)
    }

    /// Whether the code of a later `return` ends with `iconst_0`: false, or a test javac turns into a value.
    fn ends_false(&self, value: Node<'t>) -> bool {
        let value = unwrap(value);
        let ternary = value.kind() == "ternary_expression"
            && self.fixed(value.child_by_field_name("condition")).is_none()
            && value
                .child_by_field_name("alternative")
                .is_some_and(|other| self.ends_false(other));
        self.falsy(value) || tests(self.context, value) || ternary
    }

    /// Whether every `return` javac emits ends with `iconst_0`.
    fn later(&self, node: Node<'t>) -> bool {
        let field = |name: &str| node.child_by_field_name(name);
        match (
            node.kind(),
            self.fixed(field("condition")).filter(|_| node.kind() == "if_statement"),
        ) {
            ("return_statement", _) => listed(node).first().is_some_and(|value| self.ends_false(*value)),
            ("if_statement", Some(true)) => field("consequence").is_none_or(|part| self.later(part)),
            ("if_statement", Some(false)) => field("alternative").is_none_or(|part| self.later(part)),
            ("block", _) => {
                let parts = listed(node);
                let emitted = parts
                    .iter()
                    .position(|part| !self.completes(*part))
                    .map_or(parts.len(), |last| last + 1);
                parts[..emitted].iter().all(|part| self.later(*part))
            }
            _ => named_children(node)
                .into_iter()
                .filter(own_code)
                .all(|part| self.later(part)),
        }
    }

    /// Whether javac emits the code after a statement: it can go on, as far as constant tests tell.
    fn completes(&self, node: Node<'t>) -> bool {
        let field = |name: &str| node.child_by_field_name(name);
        let goes = |part: Option<Node<'t>>| part.is_none_or(|part| self.completes(part));
        let breaks = || named_children(node).iter().any(|part| holds_break(*part));
        match node.kind() {
            "return_statement" | "throw_statement" | "break_statement" | "continue_statement" | "yield_statement" => {
                false
            }
            "block" => listed(node).iter().all(|part| self.completes(*part)),
            "labeled_statement" => true,
            "if_statement" => match self.fixed(field("condition")) {
                Some(true) => goes(field("consequence")),
                Some(false) => goes(field("alternative")),
                None => field("alternative").is_none() || goes(field("consequence")) || goes(field("alternative")),
            },
            "while_statement" => self.fixed(field("condition")) != Some(true) || breaks(),
            "for_statement" => {
                field("condition").is_some_and(|condition| self.fixed(Some(condition)) != Some(true)) || breaks()
            }
            "try_statement" => {
                let handlers = listed(node).into_iter().filter(|part| part.kind() == "catch_clause");
                goes(field("body"))
                    || handlers
                        .into_iter()
                        .any(|handler| goes(handler.child_by_field_name("body")))
            }
            _ => true,
        }
    }

    /// The value of a `final` local of the method that javac folds.
    fn constant(&self, name: &str) -> Option<bool> {
        let context = self.context;
        let mut found = Vec::new();
        locals(context, self.body, name, &mut found);
        let [(declaration, declarator)] = found[..] else {
            return None;
        };
        has_modifier(declaration, "final")
            .then(|| folds::fixed(context, declarator.child_by_field_name("value")))
            .flatten()
    }
}

/// A comparison, `&&`, `||` or `!`, which javac compiles to a conditional jump unless it folds.
fn tests(context: &Context, node: Node) -> bool {
    let operator = node
        .child_by_field_name("operator")
        .map_or("", |operator| context.text(operator));
    match node.kind() {
        "binary_expression" => matches!(operator, "&&" | "||" | "==" | "!=" | "<" | ">" | "<=" | ">="),
        "unary_expression" => node.child(0).is_some_and(|first| context.text(first) == "!"),
        _ => false,
    }
}

fn holds_break(node: Node) -> bool {
    node.kind() == "break_statement" || named_children(node).into_iter().filter(own_code).any(holds_break)
}

fn locals<'t>(context: &Context, node: Node<'t>, name: &str, found: &mut Vec<(Node<'t>, Node<'t>)>) {
    for part in named_children(node).into_iter().filter(own_code) {
        if part.kind() == "local_variable_declaration" {
            let named = |declarator: &Node| {
                declarator
                    .child_by_field_name("name")
                    .is_some_and(|id| context.text(id) == name)
            };
            for declarator in part
                .children_by_field_name("declarator", &mut part.walk())
                .filter(named)
            {
                found.push((part, declarator));
            }
        }
        locals(context, part, name, found);
    }
}

/// Whether SpotBugs reads an `equals(Object)` body as always returning false.
pub fn always_false(context: &Context, body: Node) -> bool {
    let walk = Walk {
        context,
        body,
        seen: None,
    };
    walk.sequence(&listed(body)) == Some(End::Returns) && walk.later(body)
}

/// The constants the code returns before the first conditional jump or `goto` with the lines of their `return`, and
/// whether one of them is all it ever returns.
pub fn constants(context: &Context, body: Node) -> (Vec<(usize, bool)>, bool) {
    let seen = RefCell::new(Vec::new());
    let walk = Walk {
        context,
        body,
        seen: Some(&seen),
    };
    walk.sequence(&listed(body));
    let mut found = seen.borrow().clone();
    found.sort_unstable();
    found.dedup();
    let mut returns = Vec::new();
    returned_values(body, &mut returns);
    let alone = found
        .iter()
        .all(|(_, constant)| returns.iter().all(|value| walk.literal(*value) == Some(*constant)));
    (found, alone)
}

fn returned_values<'t>(node: Node<'t>, found: &mut Vec<Node<'t>>) {
    for part in named_children(node).into_iter().filter(own_code) {
        if part.kind() == "return_statement" {
            found.extend(listed(part).first());
        }
        returned_values(part, found);
    }
}

//! Counts the statements, nesting and paths of a function's body.
use super::{NESTED_ITEMS, SKIPPED};
use crate::engine::source::named_children;
use tree_sitter::Node;

const LOOPS: &[&str] = &["for_expression", "while_expression", "loop_expression"];
const SELECTS: &[&str] = &["select", "select_biased"];

pub(super) struct Counter<'t> {
    pub(super) text: &'t str,
    /// How far the offsets of the tree being counted lie from the file's: not zero inside macro arguments.
    pub(super) shift: isize,
    pub(super) nested: Vec<Node<'t>>,
    pub(super) cyclomatic: u32,
    pub(super) cognitive: u32,
    pub(super) statements: u32,
    pub(super) max_control: u32,
}

fn logical(node: Node) -> Option<&'static str> {
    if node.kind() != "binary_expression" {
        return None;
    }
    node.child_by_field_name("operator")
        .map(crate::rust::tree::kind)
        .filter(|operator| matches!(*operator, "&&" | "||"))
}

impl<'t> Counter<'t> {
    fn children(&mut self, node: Node<'t>, nesting: u32, control: u32) {
        let operator = logical(node);
        for child in named_children(node) {
            self.visit(child, nesting, control, operator);
        }
    }

    fn control(&mut self, control: u32) -> u32 {
        self.max_control = self.max_control.max(control + 1);
        control + 1
    }

    /// `nesting` is the cognitive nesting level; `control` how many control structures hold the node.
    pub(super) fn visit(&mut self, node: Node<'t>, nesting: u32, control: u32, parent: Option<&'static str>) {
        let kind = node.kind();
        if NESTED_ITEMS.contains(&kind) {
            self.nested.push(node);
            return;
        }
        if SKIPPED.contains(&kind) {
            return;
        }
        if kind == "block" {
            self.statements += named_children(node)
                .iter()
                .filter(|child| !SKIPPED.contains(&child.kind()))
                .count() as u32;
        }
        match kind {
            "if_expression" => self.branch(node, nesting, control, false),
            "match_expression" => {
                self.cognitive += 1 + nesting;
                let inner = self.control(control);
                for child in named_children(node) {
                    if child.kind() == "match_block" {
                        self.arms(child, nesting + 1, inner);
                    } else {
                        self.visit(child, nesting, control, None);
                    }
                }
            }
            _ if LOOPS.contains(&kind) => {
                self.cognitive += 1 + nesting;
                self.cyclomatic += 1;
                let inner = self.control(control);
                for child in named_children(node) {
                    if child.kind() == "block" {
                        self.visit(child, nesting + 1, inner, None);
                    } else {
                        self.visit(child, nesting, control, None);
                    }
                }
            }
            "closure_expression" => self.children(node, nesting + 1, control),
            "parenthesized_expression" => {
                for child in named_children(node) {
                    self.visit(child, nesting, control, parent);
                }
            }
            "macro_invocation" => self.invocation(node, nesting, control),
            "let_declaration" if node.child_by_field_name("alternative").is_some() => {
                self.cyclomatic += 1;
                self.cognitive += 1;
                for child in named_children(node) {
                    let inner = if child.kind() == "block" { nesting + 1 } else { nesting };
                    self.visit(child, inner, control, None);
                }
            }
            "break_expression" | "continue_expression" => {
                self.cognitive += u32::from(named_children(node).iter().any(|child| child.kind() == "label"));
                self.children(node, nesting, control);
            }
            "let_chain" => {
                let ands = crate::engine::source::children(node)
                    .iter()
                    .filter(|child| child.kind() == "&&")
                    .count() as u32;
                self.cyclomatic += ands;
                self.cognitive += u32::from(ands > 0);
                self.children(node, nesting, control);
            }
            _ => {
                if let Some(operator) = logical(node) {
                    self.cyclomatic += 1;
                    self.cognitive += u32::from(parent != Some(operator));
                }
                self.children(node, nesting, control);
            }
        }
    }

    fn invocation(&mut self, node: Node<'t>, nesting: u32, control: u32) {
        let Some(tokens) = named_children(node).into_iter().find(|kid| kid.kind() == "token_tree") else {
            return;
        };
        match self.select(node, tokens) {
            Some(arms) => self.selected(&arms, nesting, control),
            None => self.arguments(tokens, nesting, control),
        }
    }

    fn select(&self, node: Node, tokens: Node) -> Option<Vec<crate::rust::tree::Arm>> {
        let written = node.child_by_field_name("macro")?;
        let path = self
            .text
            .get(self.at(written.start_byte())..self.at(written.end_byte()))?;
        let name = path.rsplit("::").next()?.trim();
        SELECTS
            .contains(&name)
            .then(|| crate::rust::tree::select_arms(self.text, tokens, self.shift))
            .flatten()
    }

    /// The branches of a `select!`, counted as the arms of a `match`.
    fn selected(&mut self, arms: &[crate::rust::tree::Arm], nesting: u32, control: u32) {
        self.cognitive += 1 + nesting;
        let inner = self.control(control);
        self.cyclomatic += arms.len() as u32 - 1;
        for arm in arms {
            self.cyclomatic += u32::from(arm.guarded);
            if let Some(future) = arm
                .future
                .as_ref()
                .and_then(|future| Some((future.node()?, future.shift)))
            {
                self.reread(future.1, |counter| counter.visit(future.0, nesting, control, None));
            }
            for part in &arm.inside {
                if let Some(code) = part.node() {
                    self.reread(part.shift, |counter| counter.visit(code, nesting + 1, inner, None));
                }
            }
        }
    }

    /// The branches inside a macro's arguments, when they read as expressions.
    fn arguments(&mut self, tokens: Node, nesting: u32, control: u32) {
        let Some((tree, shift)) =
            crate::rust::tree::macro_arguments(self.text, self.at(tokens.start_byte()), self.at(tokens.end_byte()))
        else {
            return;
        };
        let Some(array) = crate::rust::tree::array_of(&tree) else {
            return;
        };
        self.reread(shift, |counter| counter.children(array, nesting, control));
    }

    /// Adds what `count` finds in macro text read again as Rust, `shift` from the file's offsets.
    fn reread<'r>(&mut self, shift: isize, count: impl FnOnce(&mut Counter<'r>))
    where
        't: 'r,
    {
        let mut inner = Counter {
            text: self.text,
            shift,
            nested: Vec::new(),
            cyclomatic: 0,
            cognitive: 0,
            statements: 0,
            max_control: self.max_control,
        };
        count(&mut inner);
        self.cyclomatic += inner.cyclomatic;
        self.cognitive += inner.cognitive;
        self.statements += inner.statements;
        self.max_control = inner.max_control;
    }

    fn at(&self, byte: usize) -> usize {
        (byte as isize + self.shift).max(0) as usize
    }

    /// An `if`, or an `else if` (`chained`): the `else if` and `else` add one each without nesting.
    fn branch(&mut self, node: Node<'t>, nesting: u32, control: u32, chained: bool) {
        self.cyclomatic += 1;
        self.cognitive += if chained { 1 } else { 1 + nesting };
        let inner = if chained { control } else { self.control(control) };
        let outer = if chained { control.saturating_sub(1) } else { control };
        if let Some(condition) = node.child_by_field_name("condition") {
            self.visit(condition, nesting, outer, None);
        }
        if let Some(consequence) = node.child_by_field_name("consequence") {
            self.visit(consequence, nesting + 1, inner, None);
        }
        let Some(otherwise) = node.child_by_field_name("alternative") else {
            return;
        };
        for child in named_children(otherwise) {
            match child.kind() {
                "if_expression" => self.branch(child, nesting, inner, true),
                "block" => {
                    self.cognitive += 1;
                    self.visit(child, nesting + 1, inner, None);
                }
                _ => self.visit(child, nesting, outer, None),
            }
        }
    }

    /// Each arm past the first is one more path; a guard is one more.
    fn arms(&mut self, block: Node<'t>, nesting: u32, control: u32) {
        let mut first = true;
        for arm in named_children(block) {
            if arm.kind() != "match_arm" {
                self.visit(arm, nesting, control, None);
                continue;
            }
            self.cyclomatic += u32::from(!first);
            first = false;
            let guarded = arm
                .child_by_field_name("pattern")
                .is_some_and(|pattern| pattern.child_by_field_name("condition").is_some());
            self.cyclomatic += u32::from(guarded);
            self.children(arm, nesting, control);
        }
    }
}

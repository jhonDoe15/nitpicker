//! Error Prone's nullness propagation (`com.google.errorprone.dataflow.nullnesspropagation` in Error Prone 2.50.0,
//! Apache-2.0, the non-trusting `NullnessAnalysis`) on the engine's flow graph: what a check that asks
//! `getNullness` for an expression gets. Facts are kept per access path (a local, a field chain), joined where paths
//! meet; a value the engine cannot work out the way Error Prone does is marked unsure, and the caller hands the file
//! back instead of guessing.
use std::fmt::Write as _;

mod annotated;
mod calls;
mod inference;
mod paths;
mod places;
mod run;
mod transfer;
use super::Context;
use crate::engine::source::parent;
use std::collections::HashMap;
use std::rc::Rc;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nullness {
    Nullable,
    Null,
    NonNull,
    Bottom,
}

impl Nullness {
    pub fn lub(self, other: Nullness) -> Nullness {
        match (self, other) {
            (a, b) if a == b => a,
            (Nullness::Bottom, b) => b,
            (a, Nullness::Bottom) => a,
            _ => Nullness::Nullable,
        }
    }
    pub fn glb(self, other: Nullness) -> Nullness {
        match (self, other) {
            (a, b) if a == b => a,
            (Nullness::Nullable, b) => b,
            (a, Nullness::Nullable) => a,
            _ => Nullness::Bottom,
        }
    }
    /// What the other side of a comparison that found them unequal is.
    pub fn unequal(self) -> Nullness {
        match self {
            Nullness::Nullable | Nullness::NonNull => Nullness::Nullable,
            Nullness::Null => Nullness::NonNull,
            Nullness::Bottom => Nullness::Bottom,
        }
    }
    fn shown(self) -> &'static str {
        match self {
            Nullness::Nullable => "Nullable",
            Nullness::Null => "Null",
            Nullness::NonNull => "Non-null",
            Nullness::Bottom => "Bottom",
        }
    }
}

/// A value, and whether the engine may have worked it out differently from Error Prone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Value {
    pub nullness: Nullness,
    pub unsure: bool,
}

impl Value {
    pub fn sure(nullness: Nullness) -> Value {
        Value {
            nullness,
            unsure: false,
        }
    }
    pub fn unsure(nullness: Nullness) -> Value {
        Value { nullness, unsure: true }
    }
    pub fn lub(self, other: Value) -> Value {
        Value {
            nullness: self.nullness.lub(other.nullness),
            unsure: self.unsure || other.unsure,
        }
    }
    pub fn tainted(self, unsure: bool) -> Value {
        Value {
            nullness: self.nullness,
            unsure: self.unsure || unsure,
        }
    }
}

/// What Error Prone's `getNullness` answers for an expression.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Known(Nullness),
    /// Error Prone gets no value: the expression is not in a body, or its code is never reached.
    Missing,
    /// The engine cannot tell.
    Unsure,
}

/// The values of one analysed body, by node, joined over the copies of a `finally` body.
pub struct Values {
    pub by_node: HashMap<usize, Value>,
}

/// What a file's run keeps: the bodies analysed so far, and those being analysed (a field initializer can ask for
/// another one).
#[derive(Default)]
pub struct Cache {
    units: std::cell::RefCell<HashMap<usize, Option<Rc<Values>>>>,
    pub open: std::cell::RefCell<std::collections::HashSet<usize>>,
    annotated_bounds: std::cell::OnceCell<bool>,
}

/// The body whose flow Error Prone analyses for an expression (`DataFlow.findEnclosingMethodOrLambdaOrInitializer`):
/// a method, a lambda, an initializer block or a field with an initial value.
fn unit(expression: Node) -> Option<Node> {
    let mut at = expression;
    loop {
        if matches!(
            at.kind(),
            "method_declaration" | "constructor_declaration" | "compact_constructor_declaration"
        ) {
            return Some(at);
        }
        let above = parent(at)?;
        match above.kind() {
            "class_body" | "enum_body_declarations" | "interface_body" | "annotation_type_body" => {
                if matches!(at.kind(), "block" | "static_initializer") {
                    return Some(at);
                }
            }
            "field_declaration" | "constant_declaration"
                if at.kind() == "variable_declarator" && at.child_by_field_name("value").is_some() =>
            {
                return Some(at);
            }
            "enum_body" if at.kind() == "enum_constant" => return Some(at),
            "lambda_expression" => return Some(above),
            _ => {}
        }
        at = above;
    }
}

/// The values Error Prone's analysis gives every node of the body that holds the expression, worked out once per body.
pub fn values_around<'t>(context: &Context<'t>, expression: Node<'t>) -> Option<Rc<Values>> {
    let unit = unit(expression)?;
    analysed(context, unit)
}

pub(super) fn analysed<'t>(context: &Context<'t>, unit: Node<'t>) -> Option<Rc<Values>> {
    if let Some(known) = context.nullness.units.borrow().get(&unit.id()) {
        return known.clone();
    }
    let found = run::analyse(context, unit).map(Rc::new);
    context.nullness.units.borrow_mut().insert(unit.id(), found.clone());
    found
}

/// Error Prone's answer for the expression, or `Unsure` where the engine cannot reproduce it.
pub fn nullness(context: &Context, expression: Node) -> Answer {
    let Some(values) = values_around(context, expression) else {
        return if unit(expression).is_some() {
            Answer::Unsure
        } else {
            Answer::Missing
        };
    };
    match values.by_node.get(&expression.id()) {
        Some(value) if value.unsure => Answer::Unsure,
        Some(value) => Answer::Known(value.nullness),
        None if expression.kind() == "array_initializer" => {
            let mut outer = expression;
            while let Some(around) = parent(outer).filter(|around| around.kind() == "array_initializer") {
                outer = around;
            }
            match parent(outer)
                .filter(|around| around.kind() == "array_creation_expression")
                .and_then(|around| values.by_node.get(&around.id()))
            {
                Some(value) if value.unsure => Answer::Unsure,
                Some(_) => Answer::Known(Nullness::NonNull),
                None => Answer::Missing,
            }
        }
        None => Answer::Missing,
    }
}

/// With `--debug nullness=<file>`, appends the engine's answer for every expression of the file, in the shape the
/// parity probe writes Error Prone's: path, line, start byte, end byte, node kind, answer.
pub fn dump(context: &Context, root: Node) {
    use std::io::Write;
    let Some(out) = crate::engine::settings::debug_value("nullness") else {
        return;
    };
    let mut lines = String::new();
    crate::engine::source::walk(root, |node| {
        if !node.is_named() || node.kind().ends_with("comment") || unit(node).is_none() {
            return;
        }
        let shown = match nullness(context, node) {
            Answer::Known(value) => value.shown(),
            Answer::Missing => "null",
            Answer::Unsure => "UNSURE",
        };
        let line = node.start_position().row + 1;
        let _ = writeln!(
            lines,
            "{}\t{line}\t{}\t{}\t{}\t{shown}",
            context.file.path,
            node.start_byte(),
            node.end_byte(),
            node.kind()
        );
    });
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(out) {
        let _ = file.write_all(lines.as_bytes());
    }
}

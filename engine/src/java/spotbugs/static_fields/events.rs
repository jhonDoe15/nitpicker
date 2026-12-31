//! What a method does to static fields, locks and calls, one event per instruction, in the order javac writes them.
use super::super::Context;
use super::super::dumb::numbers::values::{local_value, operator};
use super::super::dumb::order::emitted;
use super::super::fields::field_key;
use super::super::folds::fixed;
use super::super::idioms::Compiled;
use crate::engine::source::{ancestor, children, named_children, parent};
use crate::java::helpers::arguments;
use crate::java::types::expr::{Binding, Call, unwrap};
use crate::java::types::model::{Type, flag};
use std::collections::HashSet;
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub class: String,
    pub name: String,
    pub kind: Type,
    pub volatile: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lock {
    Class,
    Instance,
}

/// Code that a jump may pass over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    /// One side of a test.
    Side,
    /// The body of a loop or a case of a `switch`, which a `break` or `continue` leaves.
    Body,
    /// The body of a loop without a condition, which always runs.
    Endless,
    /// A handler of an exception.
    Handler,
}

#[derive(Debug)]
pub enum Event<'a> {
    /// A read, and whether the method just returns what it reads or tests it for `null`.
    Read(Field, bool),
    /// A write, at the assignment or update, with the value when it is a plain assignment.
    Write(Field, Node<'a>, Option<Node<'a>>),
    /// A test for `null` that guards code, with the nodes after which its two ways meet again.
    Checked(Field, Vec<usize>, Node<'a>),
    /// A call, `new` or a new array, also one javac makes for a call with a variable number of arguments.
    Call {
        is_static: bool,
        makes: bool,
    },
    Enter(Lock),
    Leave,
    /// The code of a node ends here: one side of a test, or a condition with `&&` or `||`.
    Ended(usize),
    Inside(Part),
    Outside,
    /// A `break` or `continue`.
    Jumped,
    /// An `assert`, which reads the static flag of its class.
    Asserted,
    Returned,
    Thrown,
}

impl Event<'_> {
    const CALL: Self = Event::Call {
        is_static: false,
        makes: false,
    };

    pub fn writes(&self) -> bool {
        matches!(self, Event::Write(..))
    }
}

/// The static field an expression names, when javac does not write its constant value instead.
pub fn field(context: &Context, node: Node) -> Option<Field> {
    let node = unwrap(node);
    if !matches!(node.kind(), "identifier" | "field_access") {
        return None;
    }
    let (class, name) = field_key(context, node)?;
    let (_, info) = context.resolver.index.field(&class, &name)?;
    if info.flags & flag::STATIC == 0
        || (info.flags & flag::FINAL != 0
            && (context.resolver.constant_number(node).is_some() || context.resolver.constant_string(node).is_some()))
    {
        return None;
    }
    let volatile = context.volatiles.contains(&(class.clone(), name.clone()));
    Some(Field {
        kind: info.kind.clone(),
        class,
        name,
        volatile,
    })
}

fn is_null(node: Option<Node>) -> bool {
    node.map(unwrap).is_some_and(|node| node.kind() == "null_literal")
}

/// The code a condition guards, when it is one of a statement or a `?:`.
fn guarded<'t>(holder: Node<'t>, condition: Node) -> Option<Node<'t>> {
    let field = match holder.kind() {
        "if_statement" | "ternary_expression" => "consequence",
        "while_statement" | "for_statement" => "body",
        _ => return None,
    };
    (holder.child_by_field_name("condition") == Some(condition))
        .then(|| holder.child_by_field_name(field))
        .flatten()
}

fn leaves(code: Node) -> bool {
    match code.kind() {
        "block" => children(code).into_iter().rfind(Node::is_named).is_some_and(leaves),
        kind => matches!(
            kind,
            "return_statement" | "throw_statement" | "break_statement" | "continue_statement"
        ),
    }
}

/// The `else` side of an `if` or `?:`, when the code after it runs after the other side too.
fn other_side(holder: Node, code: Node) -> Option<usize> {
    holder
        .child_by_field_name("alternative")
        .filter(|_| !leaves(code))
        .map(|side| side.id())
}

fn empty(code: Node) -> bool {
    code.kind() == ";" || (code.kind() == "block" && code.named_child_count() == 0)
}

/// The nodes after which the two ways of a test meet that is true for `null` when `truth` says so, when it guards
/// code. The ends of both sides count, as a jump leads to each.
fn ends(context: &Context, test: Node, truth: bool) -> Option<Vec<usize>> {
    let (mut node, mut truth) = (test, truth);
    loop {
        let holder = parent(node)?;
        let first = holder.child_by_field_name("left") == Some(node);
        match (holder.kind(), operator(context, holder)) {
            ("parenthesized_expression", _) | ("binary_expression", "&&") => {}
            ("unary_expression", "!") => truth = !truth,
            ("binary_expression", "||") if first && truth => return Some(vec![holder.id()]),
            ("binary_expression", "||") => {}
            ("binary_expression", _) => return None,
            _ => {
                let code = guarded(holder, node)?;
                if truth && empty(code) {
                    return None;
                }
                return Some(std::iter::once(code.id()).chain(other_side(holder, code)).collect());
            }
        }
        node = holder;
    }
}

fn lock(context: &Context, node: Node, depth: usize) -> Lock {
    let node = unwrap(node);
    let class = match node.kind() {
        "class_literal" => true,
        "method_invocation" => {
            node.child_by_field_name("name")
                .is_some_and(|name| context.text(name) == "getClass")
                && node
                    .child_by_field_name("arguments")
                    .is_some_and(|list| list.named_child_count() == 0)
        }
        _ => field(context, node).is_some(),
    };
    if class {
        return Lock::Class;
    }
    match local_value(context, node) {
        Some(value) if depth < 4 => lock(context, value, depth + 1),
        _ => Lock::Instance,
    }
}

/// Whether javac boxes a value with a call when it is stored.
fn boxed(context: &Context, target: &Type, value: Node) -> bool {
    !matches!(target, Type::Primitive(_)) && matches!(context.resolver.type_of(value), Some(Type::Primitive(_)))
}

/// The parts of a node that a jump may pass over.
fn skipped<'t>(node: Node<'t>) -> Vec<(Part, Node<'t>)> {
    let part = |kind: Part, name: &str| node.child_by_field_name(name).map(|part| (kind, part));
    let endless = node
        .child_by_field_name("condition")
        .is_none_or(|condition| unwrap(condition).kind() == "true");
    match node.kind() {
        "if_statement" | "ternary_expression" => [part(Part::Side, "consequence"), part(Part::Side, "alternative")]
            .into_iter()
            .flatten()
            .collect(),
        "while_statement" | "for_statement" if endless => part(Part::Endless, "body").into_iter().collect(),
        "do_statement" => part(Part::Endless, "body").into_iter().collect(),
        "while_statement" | "for_statement" | "enhanced_for_statement" => {
            part(Part::Body, "body").into_iter().collect()
        }
        "switch_block" => children(node).into_iter().map(|case| (Part::Body, case)).collect(),
        "try_statement" | "try_with_resources_statement" => children(node)
            .into_iter()
            .filter(|part| part.kind() == "catch_clause")
            .map(|part| (Part::Handler, part))
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether javac boxes a value this node takes: one it stores, hands to a call or returns.
pub fn boxes(context: &Context, node: Node) -> bool {
    let field = |name: &str| node.child_by_field_name(name);
    match node.kind() {
        "variable_declarator" => {
            let declared = parent(node).and_then(|holder| holder.child_by_field_name("type"));
            let declared = declared.filter(|_| field("dimensions").is_none());
            declared
                .and_then(|declared| context.resolver.type_node(declared))
                .zip(field("value"))
                .is_some_and(|(declared, value)| boxed(context, &declared, value))
        }
        "assignment_expression" => field("left")
            .and_then(|left| context.resolver.type_of(left))
            .zip(field("right"))
            .is_some_and(|(left, right)| boxed(context, &left, right)),
        "method_invocation" => {
            let listed = field("arguments").map(named_children).unwrap_or_default();
            context
                .resolver
                .resolve_call(node)
                .is_some_and(|call| super::super::nulls::forget::boxes(context, &call, &listed))
        }
        _ => false,
    }
}

/// Whether javac makes an array for the last arguments of a call.
fn packs(context: &Context, node: Node, call: &Call) -> bool {
    let given = arguments(node);
    let whole = |last: Node| {
        let kind = context.resolver.type_of(unwrap(last));
        kind.is_none_or(|kind| kind.fills_varargs())
    };
    call.method.varargs
        && !(given.len() == call.method.parameters.len() && given.last().is_some_and(|last| whole(*last)))
}

/// Whether an expression joins strings and javac cannot do it itself.
fn concatenates(context: &Context, node: Node) -> bool {
    let joined = context
        .resolver
        .type_of(node)
        .is_some_and(|kind| kind.erased().name() == "java.lang.String");
    joined && operator(context, node).starts_with('+') && context.resolver.constant_string(node).is_none()
}

/// Whether the method only returns what it reads here, or tests it for `null` to choose what runs next.
fn returned(context: &Context, read: Node) -> bool {
    let Some(holder) = parent(read) else { return false };
    match (holder.kind(), operator(context, holder)) {
        ("return_statement", _) => true,
        ("binary_expression", "==" | "!=") => {
            let null = is_null(holder.child_by_field_name("left")) || is_null(holder.child_by_field_name("right"));
            null && (ends(context, holder, true).is_some() || ends(context, holder, false).is_some())
        }
        _ => false,
    }
}

struct Lister<'c, 'a> {
    context: &'c Context<'a>,
    listed: HashSet<usize>,
    out: Vec<Event<'a>>,
}

impl<'a> Lister<'_, 'a> {
    fn visit(&mut self, node: Node<'a>) {
        if node.kind() == "synchronized_statement" {
            let body = node.child_by_field_name("body");
            for part in children(node) {
                if Some(part) == body {
                    let held = named_lock(node).map_or(Lock::Instance, |held| lock(self.context, held, 0));
                    self.out.push(Event::Enter(held));
                }
                self.part(part);
            }
            self.out.push(Event::Leave);
            return;
        }
        let written = match node.kind() {
            "assignment_expression" => node.child_by_field_name("left"),
            _ => None,
        };
        if node.kind() == "switch_block" {
            self.selected(node);
        }
        if node.kind() == "assert_statement" {
            self.out.push(Event::Asserted);
        }
        let kept = self.kept(node);
        let skipped = if kept.is_some() { Vec::new() } else { skipped(node) };
        for part in kept.unwrap_or_else(|| emitted(node)) {
            if Some(part) == written && self.target(node, part) {
                continue;
            }
            let inside = skipped.iter().find(|(_, skipped)| *skipped == part);
            if let Some((kind, _)) = inside {
                let each = node.kind() == "enhanced_for_statement" && !self.over_array(node);
                self.out.extend(each.then_some(Event::CALL));
                self.out.push(Event::Inside(*kind));
                self.out.extend(each.then_some(Event::CALL));
            }
            self.part(part);
            if inside.is_some() {
                self.out.extend([Event::Outside, Event::Ended(part.id())]);
            }
        }
        self.after(node);
    }

    /// The parts javac writes of an `if` or `?:` with a constant condition, which it does not test.
    fn kept(&self, node: Node<'a>) -> Option<Vec<Node<'a>>> {
        if !matches!(node.kind(), "if_statement" | "ternary_expression") {
            return None;
        }
        let always = fixed(self.context, node.child_by_field_name("condition"))?;
        let dropped = node.child_by_field_name(if always { "alternative" } else { "consequence" });
        let mut parts = emitted(node);
        parts.retain(|part| Some(*part) != dropped);
        Some(parts)
    }

    /// What javac writes before the cases: a `switch` on an enum looks the constant up in a static table, one on a
    /// string takes its hash.
    fn selected(&mut self, block: Node) {
        let on = parent(block)
            .and_then(|switch| switch.child_by_field_name("condition"))
            .and_then(|condition| self.context.resolver.type_of(unwrap(condition)));
        let Some(Type::Class(name, _)) = on else { return };
        let info = self.context.resolver.index.get(&name);
        let is_static = info.is_some_and(|info| info.flags & flag::ENUM != 0);
        self.call(is_static, false);
    }

    fn over_array(&self, each: Node) -> bool {
        let over = each.child_by_field_name("value");
        matches!(
            over.and_then(|over| self.context.resolver.type_of(over)),
            Some(Type::Array(_))
        )
    }

    fn part(&mut self, part: Node<'a>) {
        if self.listed.contains(&part.id()) {
            self.visit(part);
        } else if part.kind() == "lambda_expression" {
            self.call(false, false);
        }
    }

    /// Whether the left side of an assignment is a static field that is only written.
    fn target(&self, assignment: Node, left: Node) -> bool {
        operator(self.context, assignment) == "=" && field(self.context, left).is_some()
    }

    fn after(&mut self, node: Node<'a>) {
        let context = self.context;
        if boxes(context, node) {
            self.call(true, false);
        }
        match node.kind() {
            "identifier" | "field_access" => {
                let named = parent(node).is_some_and(|holder| {
                    holder.child_by_field_name("name") == Some(node)
                        || (holder.kind() == "field_access" && holder.child_by_field_name("field") == Some(node))
                });
                let label = parent(node).is_some_and(|holder| holder.kind() == "switch_label");
                if let Some(read) = field(context, node).filter(|_| !named && !label) {
                    self.out.push(Event::Read(read, returned(context, node)));
                }
            }
            "assignment_expression" => {
                let (left, right) = (node.child_by_field_name("left"), node.child_by_field_name("right"));
                if concatenates(context, node) {
                    self.call(false, false);
                }
                if let Some(written) = left.and_then(|left| field(context, left)) {
                    let plain = right.filter(|_| operator(context, node) == "=");
                    self.out.push(Event::Write(written, node, plain));
                }
            }
            "update_expression" => {
                let changed = children(node).into_iter().find(Node::is_named);
                if let Some(written) = changed.and_then(|changed| field(context, changed)) {
                    self.out.push(Event::Write(written, node, None));
                }
            }
            "binary_expression" => {
                match operator(context, node) {
                    "&&" | "||" => self.out.push(Event::Ended(node.id())),
                    "+" if concatenates(context, node) => self.call(false, false),
                    _ => {}
                }
                self.checked(node);
            }
            "method_invocation" => {
                let call = context.resolver.resolve_call(node);
                let is_static = call.as_ref().is_some_and(|call| call.method.is_static);
                self.call(is_static, call.is_some_and(|call| packs(context, node, &call)));
            }
            "object_creation_expression" | "array_creation_expression" => self.call(false, true),
            "array_initializer" if parent(node).is_none_or(|holder| holder.kind() != "array_creation_expression") => {
                self.call(false, true);
            }
            "explicit_constructor_invocation" => self.call(false, false),
            "method_reference" => self.call(false, false),
            "break_statement" | "continue_statement" => self.out.push(Event::Jumped),
            "throw_statement" => self.out.push(Event::Thrown),
            "return_statement" => {
                self.out.push(Event::Returned);
                if self.locked(node) {
                    self.out.push(Event::Leave);
                }
            }
            _ => {}
        }
    }

    fn locked(&self, node: Node) -> bool {
        let stops = ["synchronized_statement", "lambda_expression", "class_body"];
        ancestor(node, &stops).is_some_and(|around| around.kind() == "synchronized_statement")
    }

    fn call(&mut self, is_static: bool, makes: bool) {
        self.out.push(Event::Call { is_static, makes });
    }

    fn checked(&mut self, node: Node<'a>) {
        let equal = match operator(self.context, node) {
            "==" => true,
            "!=" => false,
            _ => return,
        };
        if !is_null(node.child_by_field_name("right")) {
            return;
        }
        let tested = node
            .child_by_field_name("left")
            .and_then(|left| field(self.context, left));
        if let Some((tested, ends)) = tested.zip(ends(self.context, node, equal)) {
            self.out.push(Event::Checked(tested, ends, node));
        }
    }
}

fn named_lock(statement: Node<'_>) -> Option<Node<'_>> {
    children(statement)
        .into_iter()
        .find(|part| part.kind() == "parenthesized_expression")
}

/// What the code of a method does.
pub fn of<'a>(context: &Context<'a>, method: &Compiled<'a>) -> Vec<Event<'a>> {
    let listed: HashSet<usize> = method.nodes.iter().map(Node::id).collect();
    let mut lister = Lister {
        context,
        listed,
        out: Vec::new(),
    };
    for node in &method.nodes {
        if !parent(*node).is_some_and(|holder| lister.listed.contains(&holder.id())) {
            lister.visit(*node);
        }
    }
    lister.out
}

/// A local variable or parameter.
pub fn local<'c>(context: &'c Context, node: Node) -> Option<&'c str> {
    let node = unwrap(node);
    let name = context.text(node);
    (node.kind() == "identifier" && matches!(context.resolver.binding(node, name), Some(Binding::Local(_))))
        .then_some(name)
}

//! Runs the propagation over a body's flow graph to a fixed point, and the call rule of the transfer.
use super::super::Context;
use super::paths::{self, Name};
use super::transfer::{Flow, Store, doubted, join};
use super::{Nullness, Value, Values, calls, inference, places};
use crate::engine::source::{children, named_children, parent};
use crate::java::flow::cfg::{self, Catch, Exit, unwrap};
use crate::java::flow::exceptions::landings;
use crate::java::flow::worklist::Worklist;
use crate::java::types::expr::Call;
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// A local variable the compiler takes for a constant: `final`, of a primitive or `String` type, with a constant value.
pub fn constant_local(context: &Context, identifier: Node) -> bool {
    let Some(super::super::vars::Named::Variable(declarator)) = super::super::vars::named(context, identifier) else {
        return false;
    };
    let Some(declaration) = parent(declarator).filter(|declaration| declaration.kind() == "local_variable_declaration")
    else {
        return false;
    };
    let Some(value) = declarator.child_by_field_name("value") else {
        return false;
    };
    let typed = declaration
        .child_by_field_name("type")
        .is_some_and(|kind| places::is_primitive_type(kind) || context.text(kind) == "String");
    crate::java::helpers::has_modifier(declaration, "final")
        && typed
        && declarator.child_by_field_name("dimensions").is_none()
        && (context.resolver.constant_string(value).is_some()
            || context.resolver.constant_number(value).is_some()
            || context.resolver.constant_boolean(value).is_some())
}

/// `fieldInitializerNullnessIfAvailable`: the value of a `static final` field's initializer written in this file.
/// Error Prone answers `Null` for a field met again while its own initializer is worked out.
pub fn initializer_value(context: &Context, class: &ClassInfo, field: &Field) -> Option<Value> {
    if context.project.sources.get(&class.name) != Some(&context.file.path) {
        return None;
    }
    let root = context.file.tree.root_node();
    let mut found = None;
    crate::engine::source::walk(root, |node| {
        if found.is_none()
            && node.kind() == "variable_declarator"
            && node
                .child_by_field_name("name")
                .is_some_and(|name| context.text(name) == field.name)
        {
            let declaration = parent(node)
                .filter(|declaration| matches!(declaration.kind(), "field_declaration" | "constant_declaration"));
            let owner = declaration.and_then(|declaration| {
                crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, declaration)
            });
            if owner.as_deref() == Some(class.name.as_str()) {
                found = Some(node);
            }
        }
    });
    let declarator = found?;
    let value = declarator.child_by_field_name("value")?;
    if context.nullness.open.borrow().contains(&declarator.id()) {
        return Some(Value::unsure(Nullness::Null));
    }
    let values = super::analysed(context, declarator)?;
    values
        .by_node
        .get(&unwrap(value).id())
        .or_else(|| values.by_node.get(&value.id()))
        .copied()
}

impl<'t> Flow<'_, 't> {
    /// `visitMethodInvocation`: the receiver of an instance method is non-null afterwards, the tabled arguments are
    /// known, and the result is what the callee is declared or assumed to give.
    pub fn call(&mut self, node: Node<'t>, store: &mut Store, tested: bool) -> Value {
        let context = self.context;
        let resolved = context.resolver.resolve_call(node);
        let arguments = places::arguments(node);
        let object = node.child_by_field_name("object");
        let Some(call) = resolved else {
            return self.unknown_call(node, store);
        };
        if let (false, Some(object)) = (call.method.is_static, object) {
            self.non_null(store, object, false);
        }
        let local = |at: usize| {
            arguments.get(at).copied().map(unwrap).filter(|argument| {
                argument.kind() == "identifier" && matches!(paths::name(context, *argument), Name::Local(_))
            })
        };
        if let Some(position) = calls::required(&call) {
            let from_end = if position < 0 { arguments.len() as i64 } else { 0 };
            let at = usize::try_from(from_end + position).ok();
            if let Some(argument) = at.and_then(local) {
                self.non_null(store, argument, false);
            }
        }
        if matches!(call.method.returns, Type::Primitive("boolean")) {
            let (mut holds, fails) = self.sides(&call, local(0), store);
            if let [argument] = arguments[..]
                && call.method.name == "equals"
                && local(0).is_some()
                && is_object_local(context, argument)
            {
                self.non_null(&mut holds, argument, false);
            }
            self.settle(store, holds, fails, tested);
        }
        self.result(node, &call, arguments.len())
    }

    /// What is known after a call that is true, and after one that is false.
    fn sides(&mut self, call: &Call, first: Option<Node<'t>>, store: &Store) -> (Store, Store) {
        let (mut holds, mut fails) = (store.clone(), store.clone());
        let Some(argument) = first else {
            return (holds, fails);
        };
        if let Ok(Some(name)) = paths::trackable(self.context, argument) {
            let (when_true, when_false) = calls::conditional(call);
            for (side, value) in [(&mut holds, when_true), (&mut fails, when_false)] {
                if let Some(value) = value {
                    self.set(side, name.clone(), Value::sure(value));
                }
            }
        }
        (holds, fails)
    }

    fn unknown_call(&mut self, node: Node<'t>, store: &mut Store) -> Value {
        if let Some(object) = node.child_by_field_name("object") {
            self.non_null(store, object, true);
        }
        let name = node.child_by_field_name("name");
        if name.is_some_and(|name| calls::tabled_name(self.context.text(name))) {
            self.lose("run:1");
        }
        Value::unsure(Nullness::Nullable)
    }

    /// `returnValueNullness`.
    fn result(&self, node: Node, call: &crate::java::types::expr::Call, arguments: usize) -> Value {
        let context = self.context;
        if calls::primitive_polymorphic(call, node) {
            return Value::sure(Nullness::NonNull);
        }
        let marked = calls::declared(call);
        let binary = !context.resolver.index.from_source(&call.declaring);
        let value = self.undeclared(node, call, arguments, binary);
        match marked {
            Some(marked) if binary => value.tainted(value.nullness != marked),
            Some(marked) => Value::sure(marked),
            None => value,
        }
    }

    /// What a call gives without type annotations on its result, which javac before 22 does not read from class files.
    fn undeclared(&self, node: Node, call: &crate::java::types::expr::Call, arguments: usize, binary: bool) -> Value {
        let context = self.context;
        if binary && let Some(declared) = calls::from_names(call.method.detail.annotations.iter().map(String::as_str)) {
            return Value::sure(declared);
        }
        if calls::auto_value_accessor(context, node, call, arguments) {
            return Value::sure(Nullness::NonNull);
        }
        let assumed = if calls::assumed_non_null(context.resolver.index, call) {
            Nullness::NonNull
        } else {
            Nullness::Nullable
        };
        let agreed = binary && calls::declared(call) == Some(assumed);
        let unsure = calls::generic_result(call)
            && !inference::empty(context, node)
            && !(agreed && inference::empty_without_result_marks(context, node));
        Value {
            nullness: assumed,
            unsure,
        }
    }

    fn advance(&mut self, node: Node<'t>, store: &mut Store, tested: bool) {
        if node.kind() == "array_access" && written(node) || places::type_name(self.context, node) {
            return;
        }
        let value = self.step(node, store, tested);
        self.before = Some((node.id(), value));
        if node.kind() == "identifier" && in_guard(node) && self.context.resolver.type_of(node).is_none() {
            self.doubt(store, node, value);
        }
        let value = self.dereferenced(node, store, value);
        let value = self.unboxed_value(node, store, (value, tested));
        let value = self.reshaped(node, value);
        let around = parent(node);
        if around.is_some_and(|around| {
            around.kind() == "enhanced_for_statement"
                && around.child_by_field_name("value") == Some(node)
                && !matches!(self.context.resolver.type_of(node), Some(Type::Array(_)))
        }) {
            self.non_null(store, node, false);
        }
        let value = value.tainted(super::transfer::poisoned(store));
        self.values.insert((node.id(), self.copy), value);
        if let Some(around) = around.filter(|around| around.kind() == "parenthesized_expression") {
            let raw = self.before.map_or(value, |(_, raw)| raw);
            self.values.insert((around.id(), self.copy), raw);
        }
        if node.kind() == "switch_label" {
            self.label_values(node);
        }
    }

    /// The value after a member of it was read.
    fn dereferenced(&mut self, node: Node<'t>, store: &mut Store, value: Value) -> Value {
        if places::selected(self.context, node) {
            self.non_null(store, node, value.unsure);
            Value {
                nullness: Nullness::NonNull,
                unsure: value.unsure,
            }
        } else if places::selector(node) && self.context.resolver.type_of(node).is_none() {
            let value = value.tainted(true);
            self.non_null(store, node, true);
            value
        } else {
            value
        }
    }

    fn unboxed_value(&mut self, node: Node<'t>, store: &mut Store, (value, tested): (Value, bool)) -> Value {
        if self.unboxed(node, tested) {
            let unsure = value.unsure || self.unboxed_unsure(node);
            self.non_null(store, node, unsure);
            Value {
                nullness: Nullness::NonNull,
                unsure,
            }
        } else if self.unboxed_unsure(node) {
            self.non_null(store, node, true);
            Value {
                nullness: value.nullness,
                unsure: true,
            }
        } else {
            value
        }
    }

    /// The value after the assignment, string concatenation or lambda around the node turned it into its own.
    fn reshaped(&self, node: Node<'t>, mut value: Value) -> Value {
        let is_primitive = || matches!(self.context.resolver.type_of(node), Some(Type::Primitive(_)));
        if node.kind() == "assignment_expression" && is_primitive() {
            value.nullness = Nullness::NonNull;
        }
        if self.stringified(node) {
            value.nullness = Nullness::NonNull;
            value.unsure = value.unsure || self.context.resolver.type_of(node).is_none();
        }
        let is_lambda =
            |around: Node| around.kind() == "lambda_expression" && around.child_by_field_name("body") == Some(node);
        if parent(node).is_some_and(is_lambda) {
            value.nullness = Nullness::Nullable;
        }
        value
    }

    fn label_values(&mut self, label: Node<'t>) {
        let is_constant = |part: &Node| !part.kind().contains("pattern") && part.kind() != "guard";
        for constant in named_children(label).into_iter().filter(is_constant) {
            let shown = if constant.kind() == "null_literal" {
                Nullness::Null
            } else {
                Nullness::NonNull
            };
            self.values.insert((constant.id(), self.copy), Value::sure(shown));
        }
    }

    /// An operand of `+` on text that is not text itself is turned into text, and the text is what is reported.
    fn stringified(&self, node: Node) -> bool {
        let context = self.context;
        if node.kind() == "parenthesized_expression" {
            return false;
        }
        let inner = node;
        let mut node = node;
        while let Some(around) = parent(node).filter(|around| around.kind() == "parenthesized_expression") {
            node = around;
        }
        let Some(above) = parent(node) else { return false };
        let operator = above.child_by_field_name("operator").map(|operator| operator.kind());
        let joined = match above.kind() {
            "binary_expression" => operator == Some("+") && places::textual(context, above),
            "assignment_expression" => {
                operator == Some("+=")
                    && above.child_by_field_name("right") == Some(node)
                    && above
                        .child_by_field_name("left")
                        .is_some_and(|left| places::textual(context, left))
            }
            _ => false,
        };
        joined && !places::textual(context, inner)
    }

    fn run(&mut self, start: Store) {
        self.find_exact_handlers();
        let mut work = Worklist::from_start(start, self.cfg.blocks.len(), join);
        while let Some((block, mut store)) = work.next() {
            self.copy = self.cfg.blocks[block].copy;
            self.steps_of(block, &mut store, &mut work);
            self.leave(block, &store, &mut work);
        }
        if work.is_given_up() {
            self.lose("run:2");
        }
    }

    fn landings(&self, catches: &[Vec<Catch<'t>>], node: Node<'t>) -> Vec<usize> {
        if catches.is_empty() {
            return Vec::new();
        }
        landings(self.context.resolver, catches, &places::thrown(self.context, node))
    }

    fn find_exact_handlers(&mut self) {
        let blocks = self.cfg.blocks.iter();
        let exact: Vec<usize> = blocks
            .flat_map(|block| block.steps.iter().map(|node| self.landings(&block.catches, *node)))
            .flatten()
            .collect();
        self.exact.extend(exact);
    }

    fn steps_of(&mut self, block: usize, store: &mut Store, work: &mut Worklist<Store>) {
        let catches = self.cfg.blocks[block].catches.clone();
        let is_broad = |handler: &&Catch| places::broad(self.context, handler);
        let broad: HashSet<usize> = catches
            .iter()
            .flatten()
            .filter(is_broad)
            .map(|handler| handler.block)
            .collect();
        let throw = |store: &Store, landings: &[usize], work: &mut Worklist<Store>| {
            for handler in landings {
                if broad.contains(handler) {
                    work.reach(*handler, &doubted(store, false));
                } else {
                    work.reach(*handler, store);
                }
            }
        };
        let steps = self.cfg.blocks[block].steps.clone();
        let test = match &self.cfg.blocks[block].exit {
            Exit::Branch(test, _, _) => Some(test.id()),
            _ => None,
        };
        for (position, node) in steps.iter().enumerate() {
            for handler in &broad {
                let poison = !self.exact.contains(handler);
                work.reach(*handler, &doubted(store, poison));
            }
            let landings = self.landings(&catches, *node);
            // An array read throws with what is known after it, every other step with what is known before.
            let is_late = node.kind() == "array_access" && !written(*node);
            if !is_late {
                throw(store, &landings, work);
            }
            let tested = position + 1 == steps.len() && test == Some(node.id());
            self.split = None;
            self.advance(*node, store, tested);
            if is_late {
                throw(store, &landings, work);
            }
        }
    }

    fn leave(&mut self, block: usize, store: &Store, work: &mut Worklist<Store>) {
        let block = &self.cfg.blocks[block];
        match &block.exit {
            Exit::End => {}
            Exit::Jump(to) => work.reach(*to, store),
            Exit::Any(all) => {
                for to in all {
                    work.reach(*to, store);
                }
            }
            Exit::Branch(test, holds, fails) => {
                let tested_here = block.steps.last().is_some_and(|last| last.id() == test.id());
                let split = self.split.take().filter(|_| tested_here);
                let (when_holds, when_fails) = split.as_ref().map_or((store, store), |(yes, no)| (yes, no));
                work.reach(*holds, when_holds);
                work.reach(*fails, when_fails);
            }
        }
    }
}

/// The body to run for a unit, and its parameters.
fn body(unit: Node) -> Option<(Node, Option<Node>)> {
    match unit.kind() {
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "lambda_expression" => {
            Some((
                unit.child_by_field_name("body")?,
                unit.child_by_field_name("parameters"),
            ))
        }
        "static_initializer" => Some((children(unit).into_iter().find(|part| part.kind() == "block")?, None)),
        "block" => Some((unit, None)),
        "variable_declarator" => Some((unit.child_by_field_name("value")?, None)),
        "enum_constant" => Some((unit.child_by_field_name("arguments")?, None)),
        _ => None,
    }
}

/// `initialStore`: each parameter as its annotations declare it; the others read as the default, nullable.
fn start<'t>(flow: &mut Flow<'_, 't>, parameters: Option<Node<'t>>) -> Store {
    let mut store = Store::new();
    for parameter in parameters.map_or_default(named_children) {
        if !matches!(parameter.kind(), "formal_parameter" | "spread_parameter") {
            continue;
        }
        let Some(declared) = calls::from_names(calls::declared_names(flow.context.file, parameter)) else {
            continue;
        };
        flow.set(&mut store, paths::local(parameter.id()), Value::sure(declared));
    }
    store
}

pub fn analyse(context: &Context, unit: Node) -> Option<Values> {
    let Some((body, parameters)) = body(unit) else {
        return Some(Values {
            by_node: HashMap::new(),
        });
    };
    context.nullness.open.borrow_mut().insert(unit.id());
    let graph = cfg::build_either(context.file, body, &|switch| enhanced(context, switch).unwrap_or(false));
    let mut flow = Flow::new(context, graph);
    let begin = start(&mut flow, parameters);
    flow.run(begin);
    let mut closing = false;
    crate::engine::source::walk(body, |node| {
        closing |= node.kind() == "try_with_resources_statement"
            && (caught_outside(node, body) || handled(node) && !straight(node));
    });
    if closing || undecided(context, body) {
        flow.lose("run:3");
    }
    context.nullness.open.borrow_mut().remove(&unit.id());
    let mut by_node: HashMap<usize, Value> = HashMap::new();
    for ((node, _), value) in &flow.values {
        let value = value.tainted(flow.lost);
        by_node
            .entry(*node)
            .and_modify(|known| *known = known.lub(value))
            .or_insert(value);
    }
    Some(Values { by_node })
}

/// Whether the Checker Framework takes the last case of the `switch` without a test when it has no `default`
/// (`switchExprOrEnhanced`): a `switch` expression, or an enhanced `switch` statement, one whose selector is not a
/// primitive, boxed, `String` or enum value or that has `case null` or a pattern. `None` where the selector's type is
/// unknown and nothing else tells.
fn enhanced(context: &Context, switch: Node) -> Option<bool> {
    let parts: Vec<Node> = labels(switch).iter().flat_map(|label| named_children(*label)).collect();
    if !statement(switch)
        || parts
            .iter()
            .any(|part| part.kind().contains("pattern") || part.kind() == "null_literal")
    {
        return Some(true);
    }
    let selector = switch.child_by_field_name("condition").map(unwrap)?;
    match context.resolver.type_of(selector)? {
        Type::Primitive(_) => Some(false),
        Type::Class(name, _) if name == "java.lang.String" || places::boxed(context, selector) => Some(false),
        Type::Class(name, _) => {
            let class = context.resolver.index.get(&name)?;
            Some(class.flags & flag::ENUM == 0 && class.enum_constants.is_none())
        }
        _ => Some(true),
    }
}

/// Whether the `switch` stands as a statement rather than giving a value.
fn statement(switch: Node) -> bool {
    parent(switch).is_none_or(|around| match around.kind() {
        "block"
        | "constructor_body"
        | "switch_block_statement_group"
        | "labeled_statement"
        | "expression_statement"
        | "program" => true,
        "if_statement" | "while_statement" | "for_statement" | "enhanced_for_statement" | "do_statement" => {
            around.child_by_field_name("condition") != Some(switch)
        }
        _ => false,
    })
}

fn labels(switch: Node) -> Vec<Node> {
    let cases: Vec<Node> = switch.child_by_field_name("body").map_or_default(named_children);
    cases
        .iter()
        .flat_map(|case| named_children(*case))
        .filter(|part| part.kind() == "switch_label")
        .collect()
}

/// A `switch` whose lowering depends on the selector's type, which the engine does not know.
fn undecided(context: &Context, body: Node) -> bool {
    let mut found = false;
    crate::engine::source::walk(body, |node| {
        if node.kind() == "switch_expression" && !found {
            let defaulted = labels(node).iter().any(|label| {
                label.child(0).is_some_and(|word| word.kind() == "default")
                    || crate::engine::source::children(*label)
                        .iter()
                        .any(|part| part.kind() == "default")
            });
            found = !defaulted && enhanced(context, node).is_none();
        }
    });
    found
}

/// Whether the `try` body runs straight through without a write: every step in it then throws with a store that says
/// no more than the one the implicit `close` calls would bring a handler.
fn straight(try_statement: Node) -> bool {
    let mut found = try_statement.child_by_field_name("body").is_some();
    if let Some(body) = try_statement.child_by_field_name("body") {
        crate::engine::source::walk(body, |inner| {
            found &= !matches!(
                inner.kind(),
                "assignment_expression"
                    | "update_expression"
                    | "ternary_expression"
                    | "switch_expression"
                    | "if_statement"
                    | "for_statement"
                    | "enhanced_for_statement"
                    | "while_statement"
                    | "do_statement"
                    | "try_statement"
                    | "try_with_resources_statement"
                    | "assert_statement"
            ) && !inner
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(operator.kind(), "&&" | "||"));
        });
    }
    found
}

/// A `try` with a `catch` or `finally` clause.
fn handled(try_statement: Node) -> bool {
    named_children(try_statement)
        .iter()
        .any(|part| matches!(part.kind(), "catch_clause" | "finally_clause"))
}

/// Whether the resources of a `try`-with-resources are closed inside the body of an enclosing `try` with handlers: the
/// flow graph calls `close` after the body, which can throw into those handlers with the store from there, and the
/// engine leaves those calls out.
fn caught_outside(resources: Node, body: Node) -> bool {
    let mut at = resources;
    while let Some(around) = parent(at) {
        if around.id() == body.id() || matches!(around.kind(), "lambda_expression" | "class_body") {
            break;
        }
        if matches!(around.kind(), "try_statement" | "try_with_resources_statement") {
            let in_body = around.child_by_field_name("body") == Some(at) && handled(around);
            let in_catch = at.kind() == "catch_clause"
                && named_children(around)
                    .iter()
                    .any(|part| part.kind() == "finally_clause");
            if in_body || in_catch {
                return true;
            }
        }
        at = around;
    }
    false
}

/// An array element that an `=` writes: it is a place, not a value read.
fn written(access: Node) -> bool {
    let mut node = access;
    while let Some(around) = parent(node).filter(|around| around.kind() == "parenthesized_expression") {
        node = around;
    }
    parent(node).is_some_and(|around| {
        around.kind() == "assignment_expression"
            && around.child_by_field_name("left") == Some(node)
            && around
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "=")
    })
}

fn is_object_local(context: &Context, name: Node) -> bool {
    use crate::java::types::expr::Binding;
    name.kind() == "identifier"
        && matches!(
            context.resolver.binding(name, context.text(name)),
            Some(Binding::Local(Some(Type::Class(kind, _)))) if kind == "java.lang.Object"
        )
}

fn in_guard(node: Node) -> bool {
    let kinds = [
        "guard",
        "switch_block_statement_group",
        "switch_rule",
        "class_body",
        "lambda_expression",
    ];
    crate::engine::source::ancestor(node, &kinds).is_some_and(|around| around.kind() == "guard")
}

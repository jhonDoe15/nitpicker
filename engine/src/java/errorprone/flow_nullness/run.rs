//! Runs the propagation over a body's flow graph to a fixed point, and the call rule of the transfer.
use super::super::Context;
use super::paths::{self, Name};
use super::transfer::{Flow, Store, join};
use super::{Nullness, Value, Values, calls, inference, places};
use crate::engine::source::{children, named_children, parent};
use crate::java::flow::cfg::{self, Exit, unwrap};
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use std::collections::{HashMap, VecDeque};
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
    let typed = declaration.child_by_field_name("type").is_some_and(|kind| {
        matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type")
            || context.text(kind) == "String"
    });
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
            if let Some(object) = object {
                self.non_null(store, object, true);
            }
            let named = node
                .child_by_field_name("name")
                .is_some_and(|name| calls::tabled_name(context.text(name)));
            if named {
                self.lose("run:1");
            }
            return Value::unsure(Nullness::Nullable);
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
            let at = if position < 0 {
                arguments.len() as i64 + position
            } else {
                position
            };
            if let Some(argument) = usize::try_from(at).ok().and_then(local) {
                self.non_null(store, argument, false);
            }
        }
        let boolean = matches!(call.method.returns, Type::Primitive("boolean"));
        if boolean {
            let (mut holds, mut fails) = (store.clone(), store.clone());
            let (when_true, when_false) = calls::conditional(&call);
            if let Some(argument) = local(0) {
                if let Ok(Some(name)) = paths::trackable(context, argument) {
                    for (side, value) in [(&mut holds, when_true), (&mut fails, when_false)] {
                        if let Some(value) = value {
                            self.set(side, name.clone(), Value::sure(value));
                        }
                    }
                }
            }
            let equals = call.method.name == "equals" && arguments.len() == 1 && arguments[0].kind() == "identifier";
            let object_typed = || match context.resolver.binding(arguments[0], context.text(arguments[0])) {
                Some(crate::java::types::expr::Binding::Local(Some(Type::Class(name, _)))) => {
                    name == "java.lang.Object"
                }
                _ => false,
            };
            if equals && local(0).is_some() && object_typed() {
                self.non_null(&mut holds, arguments[0], false);
            }
            self.settle(store, holds, fails, tested);
        }
        self.result(node, &call, arguments.len())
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
        if binary {
            if let Some(declared) = calls::from_names(call.method.detail.annotations.iter().map(String::as_str)) {
                return Value::sure(declared);
            }
        }
        if calls::auto_value_accessor(context, node, call, arguments) {
            return Value::sure(Nullness::NonNull);
        }
        let assumed = if calls::assumed_non_null(context.resolver.index, call) {
            Nullness::NonNull
        } else {
            Nullness::Nullable
        };
        let unsure = calls::generic_result(call) && !inference::empty(context, node);
        Value {
            nullness: assumed,
            unsure,
        }
    }

    fn advance(&mut self, node: Node<'t>, store: &mut Store, tested: bool) {
        if node.kind() == "array_access" && written(node) || places::type_name(self.context, node) {
            return;
        }
        let mut value = self.step(node, store, tested);
        self.before = Some((node.id(), value));
        let guarded = node.kind() == "identifier"
            && crate::engine::source::ancestor(
                node,
                &[
                    "guard",
                    "switch_block_statement_group",
                    "switch_rule",
                    "class_body",
                    "lambda_expression",
                ],
            )
            .is_some_and(|around| around.kind() == "guard");
        if guarded && self.context.resolver.type_of(node).is_none() {
            self.doubt(store, node, value);
        }
        if places::selected(self.context, node) {
            self.non_null(store, node, value.unsure);
            value = Value {
                nullness: Nullness::NonNull,
                unsure: value.unsure,
            };
        } else if places::selector(node) && self.context.resolver.type_of(node).is_none() {
            value = value.tainted(true);
            self.non_null(store, node, true);
        }
        if self.unboxed(node, tested) {
            let unsure = value.unsure || self.unboxed_unsure(node);
            self.non_null(store, node, unsure);
            value = Value {
                nullness: Nullness::NonNull,
                unsure,
            };
        } else if self.unboxed_unsure(node) {
            self.non_null(store, node, true);
            value = Value {
                nullness: value.nullness,
                unsure: true,
            };
        }
        if node.kind() == "assignment_expression"
            && matches!(self.context.resolver.type_of(node), Some(Type::Primitive(_)))
        {
            value = Value {
                nullness: Nullness::NonNull,
                unsure: value.unsure,
            };
        }
        if self.stringified(node) {
            value = Value {
                nullness: Nullness::NonNull,
                unsure: value.unsure || self.context.resolver.type_of(node).is_none(),
            };
        }
        if parent(node).is_some_and(|around| {
            around.kind() == "lambda_expression" && around.child_by_field_name("body") == Some(node)
        }) {
            value = Value {
                nullness: Nullness::Nullable,
                unsure: value.unsure,
            };
        }
        if let Some(around) = parent(node).filter(|around| around.kind() == "enhanced_for_statement") {
            let iterable = around.child_by_field_name("value") == Some(node)
                && !matches!(self.context.resolver.type_of(node), Some(Type::Array(_)));
            if iterable {
                self.non_null(store, node, false);
            }
        }
        let value = value.tainted(super::transfer::poisoned(store));
        self.values.insert((node.id(), self.copy), value);
        if let Some(around) = parent(node).filter(|around| around.kind() == "parenthesized_expression") {
            let raw = self.before.map_or(value, |(_, raw)| raw);
            self.values.insert((around.id(), self.copy), raw);
        }
        if node.kind() == "switch_label" {
            for constant in named_children(node)
                .into_iter()
                .filter(|part| !part.kind().contains("pattern") && part.kind() != "guard")
            {
                let shown = if constant.kind() == "null_literal" {
                    Nullness::Null
                } else {
                    Nullness::NonNull
                };
                self.values.insert((constant.id(), self.copy), Value::sure(shown));
            }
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
        let count = self.cfg.blocks.len();
        for block in &self.cfg.blocks {
            if block.catches.is_empty() {
                continue;
            }
            for node in &block.steps {
                self.exact.extend(places::landings(
                    self.context,
                    &block.catches,
                    &places::thrown(self.context, *node),
                ));
            }
        }
        let mut inputs: Vec<Option<Store>> = vec![None; count];
        inputs[0] = Some(start);
        let mut queued = vec![false; count];
        let mut queue = VecDeque::from([0usize]);
        queued[0] = true;
        let mut rounds = 0usize;
        while let Some(block) = queue.pop_front() {
            queued[block] = false;
            rounds += 1;
            if rounds > 200 * count + 1000 {
                self.lose("run:2");
                break;
            }
            let Some(mut store) = inputs[block].clone() else {
                continue;
            };
            self.copy = self.cfg.blocks[block].copy;
            let mut reach = |inputs: &mut Vec<Option<Store>>, to: usize, store: &Store| {
                if join(&mut inputs[to], store) && !queued[to] {
                    queued[to] = true;
                    queue.push_back(to);
                }
            };
            let catches = self.cfg.blocks[block].catches.clone();
            let broad: std::collections::HashSet<usize> = catches
                .iter()
                .flatten()
                .filter(|handler| places::broad(self.context, handler))
                .map(|handler| handler.block)
                .collect();
            let doubtful = |store: &Store, handler: usize| -> Store {
                if broad.contains(&handler) {
                    super::transfer::doubted(store, false)
                } else {
                    store.clone()
                }
            };
            let steps = self.cfg.blocks[block].steps.clone();
            let test = match &self.cfg.blocks[block].exit {
                Exit::Branch(test, _, _) => Some(test.id()),
                _ => None,
            };
            for (position, node) in steps.iter().enumerate() {
                let late = node.kind() == "array_access" && !written(*node);
                let landings = if catches.is_empty() {
                    Vec::new()
                } else {
                    places::landings(self.context, &catches, &places::thrown(self.context, *node))
                };
                for handler in &broad {
                    let poison = !self.exact.contains(handler);
                    reach(&mut inputs, *handler, &super::transfer::doubted(&store, poison));
                }
                if !late {
                    for handler in &landings {
                        reach(&mut inputs, *handler, &doubtful(&store, *handler));
                    }
                }
                let tested = position + 1 == steps.len() && test == Some(node.id());
                self.split = None;
                self.advance(*node, &mut store, tested);
                if late {
                    for handler in &landings {
                        reach(&mut inputs, *handler, &doubtful(&store, *handler));
                    }
                }
            }
            match &self.cfg.blocks[block].exit {
                Exit::End => {}
                Exit::Jump(to) => reach(&mut inputs, *to, &store),
                Exit::Any(all) => {
                    for to in all.clone() {
                        reach(&mut inputs, to, &store);
                    }
                }
                Exit::Branch(test, holds, fails) => {
                    let (holds, fails) = (*holds, *fails);
                    let tested_here = steps.last().is_some_and(|last| last.id() == test.id());
                    let (when_holds, when_fails) = match self.split.take().filter(|_| tested_here) {
                        Some(split) => split,
                        None => (store.clone(), store.clone()),
                    };
                    reach(&mut inputs, holds, &when_holds);
                    reach(&mut inputs, fails, &when_fails);
                }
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
    for parameter in parameters.map(named_children).unwrap_or_default() {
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
        closing |= node.kind() == "try_with_resources_statement" && (handled(node) || caught_outside(node, body));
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
    let cases: Vec<Node> = switch
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default();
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

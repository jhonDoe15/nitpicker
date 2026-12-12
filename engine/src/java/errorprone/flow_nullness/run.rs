//! Runs the propagation over a body's flow graph to a fixed point, and the call rule of the transfer.
use super::super::Context;
use super::paths::{self, Name};
use super::transfer::{Flow, Store, join};
use super::{Nullness, Value, Values, calls, inference, places};
use crate::engine::source::{children, named_children, parent};
use crate::java::flow::cfg::{self, Exit, unwrap};
use crate::java::types::model::{ClassInfo, Field, Type};
use std::collections::{HashMap, VecDeque};
use tree_sitter::Node;

/// A local variable the compiler takes for a constant: `final`, of a primitive or `String` type, with a constant value.
pub fn constant_local(context: &Context, identifier: Node) -> bool {
    let Some(super::super::vars::Named::Variable(declarator)) = super::super::vars::named(context, identifier) else { return false };
    let Some(declaration) = parent(declarator).filter(|declaration| declaration.kind() == "local_variable_declaration") else { return false };
    let Some(value) = declarator.child_by_field_name("value") else { return false };
    let typed = declaration.child_by_field_name("type").is_some_and(|kind| matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type") || context.text(kind) == "String");
    crate::java::helpers::has_modifier(declaration, "final")
        && typed
        && declarator.child_by_field_name("dimensions").is_none()
        && (context.resolver.constant_string(value).is_some() || context.resolver.constant_number(value).is_some() || context.resolver.constant_boolean(value).is_some())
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
        if found.is_none() && node.kind() == "variable_declarator" && node.child_by_field_name("name").is_some_and(|name| context.text(name) == field.name) {
            let declaration = parent(node).filter(|declaration| matches!(declaration.kind(), "field_declaration" | "constant_declaration"));
            let owner = declaration.and_then(|declaration| crate::java::types::scope::enclosing_type(context.file, context.resolver.scope, declaration));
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
    values.by_node.get(&unwrap(value).id()).or_else(|| values.by_node.get(&value.id())).copied()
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
            let named = node.child_by_field_name("name").is_some_and(|name| calls::tabled_name(context.text(name)));
            if named {
                self.lose("run:1");
            }
            return Value::unsure(Nullness::Nullable);
        };
        if let (false, Some(object)) = (call.method.is_static, object) {
            self.non_null(store, object, false);
        }
        let local = |at: usize| arguments.get(at).copied().map(unwrap).filter(|argument| argument.kind() == "identifier" && matches!(paths::name(context, *argument), Name::Local(_)));
        if let Some(position) = calls::required(&call) {
            let at = if position < 0 { arguments.len() as i64 + position } else { position };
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
                Some(crate::java::types::expr::Binding::Local(Some(Type::Class(name, _)))) => name == "java.lang.Object",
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
        let assumed = if calls::assumed_non_null(context.resolver.index, call) { Nullness::NonNull } else { Nullness::Nullable };
        let unsure = calls::generic_result(call) && !inference::empty(context, node);
        Value { nullness: assumed, unsure }
    }

    fn advance(&mut self, node: Node<'t>, store: &mut Store, tested: bool) {
        if node.kind() == "array_access" && written(node) || places::type_name(self.context, node) {
            return;
        }
        let mut value = self.step(node, store, tested);
        self.before = Some((node.id(), value));
        if places::selected(node) {
            self.non_null(store, node, value.unsure);
            if places::boxed(self.context, node) {
                value = Value { nullness: Nullness::NonNull, unsure: value.unsure };
            }
        }
        if self.unboxed(node, tested) {
            let unsure = value.unsure || self.unboxed_unsure(node);
            self.non_null(store, node, unsure);
            value = Value { nullness: Nullness::NonNull, unsure };
        } else if self.unboxed_unsure(node) {
            self.non_null(store, node, true);
            value = Value { nullness: value.nullness, unsure: true };
        }
        if self.stringified(node) {
            value = Value { nullness: Nullness::NonNull, unsure: value.unsure || self.context.resolver.type_of(node).is_none() };
        }
        if parent(node).is_some_and(|around| around.kind() == "lambda_expression" && around.child_by_field_name("body") == Some(node)) {
            value = Value { nullness: Nullness::Nullable, unsure: value.unsure };
        }
        if let Some(around) = parent(node).filter(|around| around.kind() == "enhanced_for_statement") {
            let iterable = around.child_by_field_name("value") == Some(node) && !matches!(self.context.resolver.type_of(node), Some(Type::Array(_)));
            if iterable {
                self.non_null(store, node, false);
            }
        }
        self.values.insert((node.id(), self.copy), value);
        if let Some(around) = parent(node).filter(|around| around.kind() == "parenthesized_expression") {
            let raw = self.before.map_or(value, |(_, raw)| raw);
            self.values.insert((around.id(), self.copy), raw);
        }
        if node.kind() == "switch_label" && !assumed_case(self.context, node) {
            for constant in named_children(node).into_iter().filter(|part| !part.kind().contains("pattern") && part.kind() != "guard") {
                let shown = if constant.kind() == "null_literal" { Nullness::Null } else { Nullness::NonNull };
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
                operator == Some("+=") && above.child_by_field_name("right") == Some(node) && above.child_by_field_name("left").is_some_and(|left| places::textual(context, left))
            }
            _ => false,
        };
        joined && !places::textual(context, inner)
    }

    fn run(&mut self, start: Store) {
        let count = self.cfg.blocks.len();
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
            let Some(mut store) = inputs[block].clone() else { continue };
            self.copy = self.cfg.blocks[block].copy;
            let mut reach = |inputs: &mut Vec<Option<Store>>, to: usize, store: &Store| {
                if join(&mut inputs[to], store) && !queued[to] {
                    queued[to] = true;
                    queue.push_back(to);
                }
            };
            let catches = self.cfg.blocks[block].catches.clone();
            let steps = self.cfg.blocks[block].steps.clone();
            let test = match &self.cfg.blocks[block].exit {
                Exit::Branch(test, _, _) => Some(test.id()),
                _ => None,
            };
            for (position, node) in steps.iter().enumerate() {
                if !catches.is_empty() {
                    for handler in places::landings(self.context, &catches, &places::thrown(self.context, *node)) {
                        reach(&mut inputs, handler, &store);
                    }
                }
                let tested = position + 1 == steps.len() && test == Some(node.id());
                self.split = None;
                self.advance(*node, &mut store, tested);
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
            Some((unit.child_by_field_name("body")?, unit.child_by_field_name("parameters")))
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
        let Some(declared) = calls::from_names(calls::declared_names(flow.context.file, parameter)) else { continue };
        flow.set(&mut store, paths::local(parameter.id()), Value::sure(declared));
    }
    store
}

pub fn analyse(context: &Context, unit: Node) -> Option<Values> {
    let Some((body, parameters)) = body(unit) else { return Some(Values { by_node: HashMap::new() }) };
    context.nullness.open.borrow_mut().insert(unit.id());
    let graph = cfg::build_either(context.file, body, &|switch| covered(context, switch));
    let mut flow = Flow::new(context, graph);
    let begin = start(&mut flow, parameters);
    flow.run(begin);
    let mut closing = false;
    crate::engine::source::walk(body, |node| {
        closing |= node.kind() == "try_with_resources_statement" && named_children(node).iter().any(|part| matches!(part.kind(), "catch_clause" | "finally_clause"));
    });
    if closing {
        flow.lose("run:3");
    }
    context.nullness.open.borrow_mut().remove(&unit.id());
    let mut by_node: HashMap<usize, Value> = HashMap::new();
    for ((node, _), value) in &flow.values {
        let value = value.tainted(flow.lost);
        by_node.entry(*node).and_modify(|known| *known = known.lub(value)).or_insert(value);
    }
    Some(Values { by_node })
}

/// An enhanced `switch` without `default` that the compiler checks matches every value: one with patterns or
/// `case null`, or one with qualified enum constants that names them all.
fn covered(context: &Context, switch: Node) -> bool {
    let labels = labels(switch);
    let parts: Vec<Node> = labels.iter().flat_map(|label| named_children(*label)).collect();
    let defaulted = labels.iter().any(|label| label.child(0).is_some_and(|word| word.kind() == "default") || named_children(*label).is_empty());
    if defaulted {
        return false;
    }
    if parts.iter().any(|part| part.kind().contains("pattern") || part.kind() == "null_literal") {
        return true;
    }
    if !parts.iter().any(|part| matches!(part.kind(), "field_access" | "scoped_identifier")) {
        return false;
    }
    let selector = switch.child_by_field_name("condition").map(unwrap);
    let Some(Type::Class(name, _)) = selector.and_then(|selector| context.resolver.type_of(selector)) else { return false };
    let Some(count) = context.resolver.index.get(&name).and_then(|class| class.enum_constants) else { return false };
    let mut names: Vec<&str> = parts.iter().map(|part| context.text(*part).rsplit('.').next().unwrap_or_default()).collect();
    names.sort_unstable();
    names.dedup();
    names.len() >= count as usize
}

fn labels(switch: Node) -> Vec<Node> {
    let cases: Vec<Node> = switch.child_by_field_name("body").map(named_children).unwrap_or_default();
    cases.iter().flat_map(|case| named_children(*case)).filter(|part| part.kind() == "switch_label").collect()
}

/// The last case of an exhaustive `switch` is taken without comparing: its constants get no value.
fn assumed_case(context: &Context, label: Node) -> bool {
    let Some(case) = parent(label) else { return false };
    let Some(switch) = parent(case).and_then(parent) else { return false };
    let cases: Vec<Node> = parent(case).map(named_children).unwrap_or_default().into_iter().filter(|case| matches!(case.kind(), "switch_block_statement_group" | "switch_rule")).collect();
    let defaulted = labels(switch).iter().any(|label| label.child(0).is_some_and(|word| word.kind() == "default") || named_children(*label).is_empty());
    let statement = parent(switch).is_none_or(|around| match around.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" | "labeled_statement" | "expression_statement" | "program" => true,
        "if_statement" | "while_statement" | "for_statement" | "enhanced_for_statement" | "do_statement" => around.child_by_field_name("condition") != Some(switch),
        _ => false,
    });
    (!statement && !defaulted || covered(context, switch)) && cases.last() == Some(&case)
}

/// An array element that an `=` writes: it is a place, not a value read.
fn written(access: Node) -> bool {
    let mut node = access;
    while let Some(around) = parent(node).filter(|around| around.kind() == "parenthesized_expression") {
        node = around;
    }
    parent(node).is_some_and(|around| {
        around.kind() == "assignment_expression" && around.child_by_field_name("left") == Some(node) && around.child_by_field_name("operator").is_some_and(|operator| operator.kind() == "=")
    })
}

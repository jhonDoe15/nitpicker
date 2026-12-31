//! What a call, a constructor or a component does with a value it is given.
use super::{Flow, Use, all};
use crate::typescript::lossy_json::flow::METHOD;
use crate::typescript::lossy_json::flow::names::{is_date_library, is_revival, is_stored_as_text, mutates};
use crate::typescript::lossy_json::project::{File, Top, declared};
use crate::typescript::lossy_json::reads::setters::state_of;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference, ObjectExpression, ObjectPropertyKind};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const SAME: [&str; 3] = ["structuredClone", "resolve", "all"];

fn sets(object: &ObjectExpression, name: Option<&String>) -> bool {
    object.properties.iter().any(|each| match each {
        ObjectPropertyKind::ObjectProperty(property) => {
            name.is_some_and(|name| property.key.is_specific_static_name(name))
        }
        ObjectPropertyKind::SpreadProperty(_) => false,
    })
}

/// The order is told by a date library, which takes the date as text too.
fn is_dated(file: &File, comparator: Span) -> bool {
    file.nodes.within(comparator).any(|(_, kind)| {
        matches!(kind, AstKind::CallExpression(call) if matches!(&call.callee, Expression::Identifier(name)
            if file.module.import(&name.name).is_some_and(|(source, _)| is_date_library(source))))
    })
}

impl<'f, 'b> Flow<'f, 'b> {
    /// The callback of a list method or of a promise, given the value or an item of it.
    fn callback(&self, call: NodeId, given: &'b Argument<'b>, at: usize, path: &[String], keep: bool) -> Use {
        let back = keep.then_some(call);
        match given.as_expression().map(Expression::get_inner_expression) {
            Some(value @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))) => {
                let found = self.into(self.file, Top::Value(value), at, path, back);
                found.unwrap_or_else(|| self.gone())
            }
            Some(Expression::Identifier(name)) => {
                if let Some(state) = self
                    .file
                    .nodes
                    .symbol(name)
                    .and_then(|symbol| state_of(&self.file.nodes, symbol))
                {
                    return match state.value {
                        Some(symbol) => self.binding(symbol, path),
                        None => Use::Silent,
                    };
                }
                self.named_function(&name.name, at, path, back)
            }
            _ => self.gone(),
        }
    }

    pub fn named_function(&self, name: &str, at: usize, path: &[String], call: Option<NodeId>) -> Use {
        let found = declared(self.file, name, &mut |file, found| {
            self.into(file, found, at, path, call)
        });
        found.flatten().unwrap_or_else(|| self.gone())
    }

    /// `value.map(...)` and the like, where `call` is the whole call.
    pub(super) fn list(&self, call: NodeId, name: &str, path: &[String]) -> Use {
        let AstKind::CallExpression(found) = self.file.nodes.semantic.nodes().kind(call) else {
            return Use::Silent;
        };
        let first = found.arguments.first();
        let given =
            |at: usize, keep: bool| first.map_or(Use::Silent, |given| self.callback(call, given, at, path, keep));
        match name {
            "map" | "flatMap" | "then" => given(0, true),
            "forEach" | "some" | "every" | "findIndex" => given(0, false),
            "filter" | "find" | "findLast" => all([given(0, false), self.node(call, path)]),
            "sort" | "toSorted" if first.is_some_and(|by| is_dated(self.file, by.span())) => Use::Silent,
            "sort" | "toSorted" => all([given(0, false), given(1, false), self.node(call, path)]),
            "reduce" => given(1, true),
            "slice" | "reverse" | "toReversed" | "concat" | "at" | "splice" | "catch" | "finally" => {
                self.node(call, path)
            }
            _ => Use::Silent,
        }
    }

    pub fn argument(&self, id: NodeId, call: &'b CallExpression<'b>, at: usize, path: &[String]) -> Use {
        let (name, owner) = match call.callee.get_inner_expression() {
            Expression::Identifier(name) => (name.name.as_str(), None),
            Expression::StaticMemberExpression(member) => (member.property.name.as_str(), Some(&member.object)),
            _ => return self.gone(),
        };
        if let Expression::Identifier(identifier) = call.callee.get_inner_expression()
            && let Some(symbol) = self.file.nodes.symbol(identifier)
            && let Some(state) = state_of(&self.file.nodes, symbol)
        {
            return match state.value {
                Some(value) => self.binding(value, path),
                None => Use::Silent,
            };
        }
        if is_stored_as_text(self.file, call, name, owner) {
            return Use::Silent;
        }
        let owned = |wanted: &str| matches!(owner, Some(Expression::Identifier(owner)) if owner.name == wanted);
        if owned("Object") && name == "assign" {
            let instance = matches!(call.arguments.first().and_then(Argument::as_expression),
                Some(first) if matches!(first.get_inner_expression(), Expression::NewExpression(_)));
            if instance && self.kind == METHOD {
                return Use::Silent;
            }
            let later = call.arguments.iter().skip(at + 1);
            let replaced = later.filter_map(Argument::as_expression).any(|each| {
                matches!(each.get_inner_expression(), Expression::ObjectExpression(object)
                    if sets(object, path.first()))
            });
            return match (replaced, at) {
                (true, 0) => Use::Written,
                (true, _) => Use::Silent,
                _ => self.node(id, path),
            };
        }
        if owned("Array") && name == "from" && !path.is_empty() {
            return match call.arguments.get(1) {
                Some(map) => self.callback(id, map, 0, path, true),
                None => self.node(id, path),
            };
        }
        if owned("Object") && matches!(name, "values" | "entries") {
            let used = self.node(id, path);
            return if used == Use::Written { used } else { Use::Silent };
        }
        if owned("Object") || owned("Array") {
            return Use::Silent;
        }
        if SAME.contains(&name) {
            return self.node(id, path);
        }
        if name == "Number" && owner.is_none() {
            return if path.is_empty() && self.kind == "Date" {
                Use::Needed
            } else {
                Use::Silent
            };
        }
        if is_revival(self.file, name, owner) {
            let discarded = matches!(self.file.nodes.above(id).1, AstKind::ExpressionStatement(_));
            return if discarded && mutates(name) {
                Use::Written
            } else {
                Use::Silent
            };
        }
        self.project_call(id, call, at, path, name, owner)
    }

    fn project_call(
        &self,
        id: NodeId,
        call: &'b CallExpression<'b>,
        at: usize,
        path: &[String],
        name: &str,
        owner: Option<&'b Expression<'b>>,
    ) -> Use {
        let spread = call
            .arguments
            .iter()
            .take(at + 1)
            .any(|each| matches!(each, Argument::SpreadElement(_)));
        if spread {
            return self.gone();
        }
        match owner {
            None => {
                let local = matches!(call.callee.get_inner_expression(), Expression::Identifier(callee)
                    if self.is_parameter(callee));
                if local {
                    return self.gone();
                }
                let found = declared(self.file, name, &mut |file, found| {
                    self.into(file, found, at, path, Some(id))
                        .or_else(|| self.bodiless(found))
                });
                found.flatten().unwrap_or_else(|| self.gone())
            }
            Some(Expression::ThisExpression(_)) => self.own_method(id, name, at, path),
            Some(_) => self.gone(),
        }
    }

    fn is_parameter(&self, name: &IdentifierReference) -> bool {
        let symbol = self.file.nodes.symbol(name);
        symbol.is_some_and(|symbol| matches!(self.file.nodes.declaration(symbol), AstKind::FormalParameter(_)))
    }

    /// A function that is only declared: what it says it returns is taken at its word.
    fn bodiless(&self, found: Top) -> Option<Use> {
        let Top::Function(function) = found else {
            return None;
        };
        let written = function.return_type.as_ref()?;
        let text = &self.file.module.text;
        let told = text.get(written.span.start as usize..written.span.end as usize)?;
        told.contains(self.kind).then_some(Use::Silent)
    }

    fn own_method(&self, call: NodeId, name: &str, at: usize, path: &[String]) -> Use {
        let around = self
            .file
            .nodes
            .semantic
            .nodes()
            .ancestor_kinds(call)
            .find(|kind| matches!(kind, AstKind::Class(_)));
        let Some(class) = around else { return self.gone() };
        for (id, kind) in self.file.nodes.within(class.span()) {
            let AstKind::MethodDefinition(method) = kind else {
                continue;
            };
            if method.key.name().is_some_and(|key| key == name) {
                let body = self.file.nodes.within(method.value.span);
                let function = body.into_iter().find(|(_, kind)| matches!(kind, AstKind::Function(_)));
                if let Some((function, _)) = function {
                    return self.enter(self.file, function, &method.value.params, at, path, Some(call));
                }
                return self.node(id, path);
            }
        }
        self.gone()
    }
}

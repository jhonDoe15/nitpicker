//! The places that give a value a type: casts, declarations, returns, parameters, setters, clients and hooks.
mod hooks;
pub mod props;

use super::raw::{Raw, callee};
use super::setters::state_of;
use super::wrappers::wrapper_of;
use super::{Read, Start, clients};
use crate::typescript::lossy_json::project::{File, Top, declared};
use crate::typescript::lossy_json::types::{Lost, lost};
use hooks::{hook, is_hook, state};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, AssignmentTarget, CallExpression, Expression, PropertyKey, TSType, TSTypeName};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const MAX_DEPTH: usize = 4;

fn is_typed(written: &TSType) -> bool {
    match written {
        TSType::TSAnyKeyword(_) | TSType::TSUnknownKeyword(_) => false,
        TSType::TSTypeReference(reference) => !matches!(&reference.type_name,
            TSTypeName::IdentifierReference(name) if name.name == "const"),
        _ => true,
    }
}

impl<'b> File<'b> {
    /// The value got its type before, where it is reported.
    pub fn is_cast(&self, value: &'b Expression<'b>, depth: usize) -> bool {
        match value.without_parentheses() {
            Expression::TSAsExpression(cast) => is_typed(&cast.type_annotation),
            Expression::TSTypeAssertion(cast) => is_typed(&cast.type_annotation),
            Expression::AwaitExpression(waited) => self.is_cast(&waited.argument, depth),
            Expression::LogicalExpression(either) => self.is_cast(&either.left, depth),
            Expression::Identifier(name) if depth < MAX_DEPTH => {
                let declared = self.nodes.symbol(name).and_then(|symbol| self.nodes.declarator(symbol));
                declared.is_some_and(|declared| {
                    declared.type_annotation.is_some()
                        || declared.init.as_ref().is_some_and(|init| self.is_cast(init, depth + 1))
                })
            }
            _ => false,
        }
    }

    fn untyped(&self, value: &'b Expression<'b>) -> Option<Raw> {
        self.raw(value, 0).filter(|_| !self.is_cast(value, 0))
    }

    /// Every name in the type is one that the file declares or imports at its top level.
    fn is_followed(&self, written: &TSType) -> bool {
        let scoping = self.nodes.semantic.scoping();
        self.nodes
            .names(written.span())
            .all(|name| scoping.symbol_scope_id(name) == scoping.root_scope_id())
    }

    pub(super) fn given(&self, written: &'b TSType<'b>) -> Option<(String, Vec<Lost>)> {
        let followed = is_typed(written) && self.is_followed(written);
        followed.then(|| (self.nodes.text(written.span()).to_string(), lost(self.module, written)))
    }

    /// The type that the function around a node says it returns.
    fn return_type(&self, function: NodeId) -> Option<&'b TSType<'b>> {
        let annotation = match self.nodes.semantic.nodes().kind(function) {
            AstKind::Function(found) => found.return_type.as_deref(),
            AstKind::ArrowFunctionExpression(found) => found.return_type.as_deref(),
            _ => None,
        };
        annotation.map(|annotation| &annotation.type_annotation)
    }

    fn annotation_of(&self, target: &'b AssignmentTarget<'b>) -> Option<(&'b TSType<'b>, Start<'b>)> {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(name) => {
                let symbol = self.nodes.symbol(name)?;
                let annotation = self.nodes.declarator(symbol)?.type_annotation.as_ref()?;
                Some((&annotation.type_annotation, Start::Binding(symbol)))
            }
            AssignmentTarget::StaticMemberExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                let nodes = self.nodes.within(self.module.program.span);
                let fields = nodes.filter_map(|(_, kind)| match kind {
                    AstKind::PropertyDefinition(field)
                        if field.span.start < member.span.start
                            && matches!(&field.key, PropertyKey::StaticIdentifier(key)
                                if key.name == member.property.name) =>
                    {
                        field.type_annotation.as_ref()
                    }
                    _ => None,
                });
                Some((&fields.last()?.type_annotation, Start::Gone))
            }
            _ => None,
        }
    }
}

fn found<'b>(node: NodeId, at: Span, told: (String, Vec<Lost>), raw: Raw, start: Start<'b>) -> Option<Read<'b>> {
    Some(Read {
        at,
        node,
        written: told.0,
        lost: told.1,
        around: 0,
        held: None,
        raw,
        start,
        flattened: false,
    })
}

/// The name that the value is held under where it gets its type, so that writes to it count.
fn held(file: &File, kind: AstKind) -> Option<SymbolId> {
    let value = match kind {
        AstKind::TSAsExpression(cast) => &cast.expression,
        AstKind::ReturnStatement(statement) => statement.argument.as_ref()?,
        AstKind::ArrowFunctionExpression(arrow) => arrow.get_expression()?,
        _ => return None,
    };
    match value.get_inner_expression() {
        Expression::Identifier(name) => file.nodes.symbol(name),
        _ => None,
    }
}

pub(super) fn read<'b>(file: &File<'b>, id: NodeId, kind: AstKind<'b>) -> Option<Read<'b>> {
    let held = held(file, kind);
    typed(file, id, kind).map(|read| Read { held, ..read })
}

fn typed<'b>(file: &File<'b>, id: NodeId, kind: AstKind<'b>) -> Option<Read<'b>> {
    match kind {
        AstKind::TSAsExpression(cast) => {
            let raw = file.raw(&cast.expression, 0)?;
            let at = cast.expression.span().merge(cast.span);
            found(id, at, file.given(&cast.type_annotation)?, raw, Start::Node(id))
        }
        AstKind::TSTypeAssertion(cast) => {
            let raw = file.raw(&cast.expression, 0)?;
            let told = file.given(&cast.type_annotation)?;
            found(id, cast.span, told, raw, Start::Node(id))
        }
        AstKind::VariableDeclarator(declarator) => {
            let written = &declarator.type_annotation.as_ref()?.type_annotation;
            let raw = file.untyped(declarator.init.as_ref()?)?;
            let start = Start::Pattern(&declarator.id);
            found(id, declarator.span, file.given(written)?, raw, start)
        }
        AstKind::AssignmentExpression(assignment) => {
            let raw = file.untyped(&assignment.right)?;
            let (written, start) = file.annotation_of(&assignment.left)?;
            found(id, assignment.span, file.given(written)?, raw, start)
        }
        AstKind::ReturnStatement(statement) => {
            let function = file.nodes.function(id)?;
            let written = file.return_type(function)?;
            let raw = file.untyped(statement.argument.as_ref()?)?;
            found(id, statement.span, file.given(written)?, raw, Start::Result(function))
        }
        AstKind::ArrowFunctionExpression(arrow) => {
            let written = &arrow.return_type.as_ref()?.type_annotation;
            let raw = file.untyped(arrow.get_expression()?)?;
            let body = arrow.get_expression()?.span();
            found(id, body, file.given(written)?, raw, Start::Result(id))
        }
        AstKind::FormalParameter(parameter) => {
            let written = &parameter.type_annotation.as_ref()?.type_annotation;
            let function = file.nodes.function(id)?;
            let AstKind::CallExpression(call) = file.nodes.above(function).1 else {
                return None;
            };
            let ("then", Some(before)) = callee(call)? else {
                return None;
            };
            let raw = file.untyped(before)?;
            let start = Start::Pattern(&parameter.pattern);
            found(id, parameter.span, file.given(written)?, raw, start)
        }
        AstKind::CallExpression(call) => called(file, id, call),
        _ => None,
    }
}

/// The state that `setter` writes gets `raw`.
fn set<'b>(file: &File<'b>, id: NodeId, at: Span, setter: &'b Expression<'b>, raw: Raw) -> Option<Read<'b>> {
    let Expression::Identifier(name) = setter.get_inner_expression() else {
        return None;
    };
    let state = state_of(&file.nodes, file.nodes.symbol(name)?)?;
    let start = state.value.map_or(Start::Nowhere, Start::Binding);
    found(id, at, file.given(state.written?)?, raw, start)
}

fn under(path: &str, lost: Vec<Lost>) -> Vec<Lost> {
    let under = |lost: Lost| Lost {
        path: std::iter::once(path.to_string()).chain(lost.path).collect(),
        kind: lost.kind,
    };
    lost.into_iter().map(under).collect()
}

fn around<'b>(read: Option<Read<'b>>, around: usize) -> Option<Read<'b>> {
    read.map(|read| Read { around, ..read })
}

fn called<'b>(file: &File<'b>, id: NodeId, call: &'b CallExpression<'b>) -> Option<Read<'b>> {
    let (name, owner) = callee(call)?;
    if let Some(read) = props::read(file, id, call) {
        return Some(read);
    }
    if name == "useState" && owner.is_none() {
        return state(file, id, call);
    }
    if is_hook(name) && owner.is_none() {
        return hook(file, id, call, name);
    }
    if owner.is_none()
        && let Some(first) = call.arguments.first().and_then(Argument::as_expression)
        && let Some(raw) = file.untyped(first)
        && let Some(read) = set(file, id, call.span, &call.callee, raw)
    {
        return Some(read);
    }
    if name == "then"
        && let Some(before) = owner
        && let Some(step) = call.arguments.first().and_then(Argument::as_expression)
        && let Expression::Identifier(setter) = step
        && let Some(raw) = file.untyped(before)
    {
        return set(file, id, setter.span, step, raw);
    }
    if let Some(written) = call
        .type_arguments
        .as_ref()
        .and_then(|arguments| arguments.params.first())
    {
        let library = if clients::answers(file, call) {
            Some(Some("data"))
        } else {
            (clients::reads_json(file, call) || clients::fetches(file, call)).then_some(None)
        };
        if let Some(wrapped) = library {
            let (shown, lost) = file.given(written)?;
            let (lost, outer) = match wrapped {
                Some(member) => (under(member, lost), 1),
                None => (lost, 0),
            };
            return around(
                found(id, call.span, (shown, lost), Raw::default(), Start::Node(id)),
                outer,
            );
        }
        let wrapper = wrapper_of(file, call, 0)?;
        let told = (file.nodes.text(written.span()).to_string(), wrapper.lost);
        return around(found(id, call.span, told, wrapper.raw, Start::Node(id)), wrapper.around);
    }
    parameter(file, id, call, name)
}

/// A function of the project takes the value as a parameter with a written type.
fn parameter<'b>(file: &File<'b>, id: NodeId, call: &'b CallExpression<'b>, name: &str) -> Option<Read<'b>> {
    if !matches!(call.callee, Expression::Identifier(_)) {
        return None;
    }
    let (at, raw) = call
        .arguments
        .iter()
        .enumerate()
        .find_map(|(at, argument)| Some((at, file.untyped(argument.as_expression()?)?)))?;
    let told = declared(file, name, &mut |file, found| {
        let params = match found {
            Top::Function(function) if function.type_parameters.is_none() => &function.params,
            other => match other.value()?.get_inner_expression() {
                Expression::ArrowFunctionExpression(arrow) if arrow.type_parameters.is_none() => &arrow.params,
                _ => return None,
            },
        };
        let written = &params.items.get(at)?.type_annotation.as_ref()?.type_annotation;
        file.given(written)
    })
    .flatten()?;
    found(id, call.span, told, raw, Start::Argument(id, call, at))
}

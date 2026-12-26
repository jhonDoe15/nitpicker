//! Whether an object or a list still holds what it was made with: only when all code that uses it just reads it.
use super::super::module::member;
use super::eval::{Eval, MAX_DEPTH};
use super::values::{State, Val};
use crate::typescript::client_env::apps::config::literal;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, ForStatementLeft, FormalParameters, IdentifierReference,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;
use std::collections::{BTreeMap, HashSet};

/// Methods of a list that leave it as it is.
const READING: [&str; 25] = [
    "at",
    "concat",
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "reduce",
    "reduceRight",
    "slice",
    "some",
    "toSorted",
    "toString",
    "values",
];
const CHECKS: [&str; 4] = ["parse", "parseAsync", "safeParse", "safeParseAsync"];
const COPIES: [&str; 7] = ["Set", "Map", "Error", "URLSearchParams", "Boolean", "String", "Array"];

/// What code does with an object or a list after it is made.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kept {
    Same,
    /// A list that only gets more entries.
    Grows,
    Changes,
}

/// Where a use leads: to an answer, or on with what the expression around it holds.
enum Step<'v> {
    Is(Kept),
    On(&'v Val),
}

fn holds_others(value: &Val) -> bool {
    matches!(value.state, State::Object(_) | State::List(_))
}

/// An object or list inside this one.
fn inner(value: &Val) -> Option<&Val> {
    match &value.state {
        State::Object(entries) => entries.values().find(|each| holds_others(each)),
        State::List(entries) => entries.iter().find(|each| holds_others(each)),
        _ => None,
    }
}

fn inner_kept(value: &Val) -> Kept {
    if inner(value).is_some() {
        Kept::Changes
    } else {
        Kept::Same
    }
}

/// `x.url = ...`, `x.count++`, `delete x.url` and the like.
fn is_written(above: AstKind, own: Span) -> bool {
    match above {
        AstKind::AssignmentExpression(write) => write.left.span().contains_inclusive(own),
        AstKind::ForOfStatement(each) => each.left.span().contains_inclusive(own),
        AstKind::ForInStatement(each) => each.left.span().contains_inclusive(own),
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::Delete,
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::ObjectAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetWithDefault(_)
        | AstKind::AssignmentTargetPropertyProperty(_) => true,
        _ => false,
    }
}

impl<'b> Eval<'_, 'b> {
    /// What the module does with the object or list that a name holds.
    pub fn kept(&self, symbol: SymbolId, value: &Val) -> Kept {
        self.kept_by(symbol, value, &mut HashSet::new())
    }

    /// The same for an object whose entries do not matter.
    pub fn is_only_read(&self, name: &IdentifierReference) -> bool {
        let object = Val::of(State::Object(BTreeMap::new()));
        self.module
            .symbol(name)
            .is_some_and(|symbol| self.kept(symbol, &object) == Kept::Same)
    }

    fn kept_by(&self, symbol: SymbolId, value: &Val, seen: &mut HashSet<SymbolId>) -> Kept {
        if !holds_others(value) || !seen.insert(symbol) {
            return Kept::Same;
        }
        let uses = self.module.value_uses(symbol);
        uses.map(|id| self.used(id, value, seen)).max().unwrap_or(Kept::Same)
    }

    /// Follows one use outwards for as long as the expression is still the object, or one inside it.
    fn used(&self, start: NodeId, whole: &Val, seen: &mut HashSet<SymbolId>) -> Kept {
        let (mut id, mut value) = (start, whole);
        loop {
            let own = self.module.span(id);
            let (next, above) = self.module.above(id);
            if id != start && is_written(above, own) {
                return Kept::Changes;
            }
            match self.step(above, own, next, value, seen) {
                Step::Is(kept) if kept == Kept::Grows && value != whole => return Kept::Changes,
                Step::Is(kept) => return kept,
                Step::On(more) => (id, value) = (next, more),
            }
        }
    }

    fn step<'v>(
        &self,
        above: AstKind<'b>,
        own: Span,
        id: NodeId,
        value: &'v Val,
        seen: &mut HashSet<SymbolId>,
    ) -> Step<'v> {
        let is_own = |span: Span| span.contains_inclusive(own);
        Step::Is(match above {
            AstKind::StaticMemberExpression(member) => {
                return self.member(id, member.property.name.as_str(), value, seen);
            }
            AstKind::ComputedMemberExpression(member) if is_own(member.object.span()) => {
                return match literal(&member.expression) {
                    Some(name) => self.member(id, &name, value, seen),
                    None => self.entry(id, inner(value)),
                };
            }
            AstKind::LogicalExpression(_) => return Step::On(value),
            AstKind::ConditionalExpression(choice) if !is_own(choice.test.span()) => return Step::On(value),
            AstKind::CallExpression(call) => self.handed(call, own, value, seen),
            AstKind::NewExpression(new) => match new.callee.get_inner_expression() {
                Expression::Identifier(name) if COPIES.contains(&name.name.as_str()) => inner_kept(value),
                _ => Kept::Changes,
            },
            AstKind::SpreadElement(_) => inner_kept(value),
            AstKind::ForOfStatement(each) => match (inner(value), &each.left) {
                (None, _) => Kept::Same,
                (Some(entry), ForStatementLeft::VariableDeclaration(declared)) => {
                    let pattern = declared.declarations.first().map(|first| &first.id);
                    pattern.map_or(Kept::Changes, |pattern| self.named(pattern, entry, seen))
                }
                _ => Kept::Changes,
            },
            AstKind::VariableDeclarator(declarator) => self.named(&declarator.id, value, seen),
            AstKind::ConditionalExpression(_)
            | AstKind::ComputedMemberExpression(_)
            | AstKind::BinaryExpression(_)
            | AstKind::UnaryExpression(_)
            | AstKind::TemplateLiteral(_)
            | AstKind::ExpressionStatement(_)
            | AstKind::IfStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::JSXExpressionContainer(_)
            | AstKind::JSXSpreadAttribute(_)
            | AstKind::ExportDefaultDeclaration(_)
            | AstKind::ExportSpecifier(_) => Kept::Same,
            _ => Kept::Changes,
        })
    }

    /// Another name for the object, which must keep it as well.
    fn named(&self, pattern: &BindingPattern, value: &Val, seen: &mut HashSet<SymbolId>) -> Kept {
        match pattern {
            BindingPattern::BindingIdentifier(id) => match id.symbol_id.get().map(|to| self.kept_by(to, value, seen)) {
                Some(Kept::Same) => Kept::Same,
                _ => Kept::Changes,
            },
            _ => inner_kept(value),
        }
    }

    /// What is read out of the object: one inside it goes on, anything else can only be replaced here.
    fn entry<'v>(&self, id: NodeId, entry: Option<&'v Val>) -> Step<'v> {
        match entry {
            Some(entry) if holds_others(entry) => Step::On(entry),
            _ if is_written(self.module.above(id).1, self.module.span(id)) => Step::Is(Kept::Changes),
            _ => Step::Is(Kept::Same),
        }
    }

    fn member<'v>(&self, id: NodeId, name: &str, value: &'v Val, seen: &mut HashSet<SymbolId>) -> Step<'v> {
        let own = self.module.span(id);
        if let AstKind::CallExpression(call) = self.module.above(id).1
            && call.callee.span().contains_inclusive(own)
        {
            return Step::Is(match &value.state {
                State::List(_) if matches!(name, "push" | "unshift") => Kept::Grows,
                State::List(_) if READING.contains(&name) => match inner(value) {
                    Some(entry) => self.walked_over(call, entry, seen),
                    None => Kept::Same,
                },
                State::Object(_) if matches!(name, "hasOwnProperty" | "toString") => Kept::Same,
                _ => Kept::Changes,
            });
        }
        self.entry(
            id,
            match &value.state {
                State::Object(entries) => entries.get(name),
                _ => None,
            },
        )
    }

    /// `list.forEach((entry) => ...)` over objects: the function must leave each as it is.
    fn walked_over(&self, call: &CallExpression<'b>, entry: &Val, seen: &mut HashSet<SymbolId>) -> Kept {
        let [only] = call.arguments.as_slice() else {
            return Kept::Changes;
        };
        let params = match only.as_expression().map(Expression::get_inner_expression) {
            Some(Expression::ArrowFunctionExpression(arrow)) => Some(&arrow.params),
            Some(Expression::FunctionExpression(function)) => Some(&function.params),
            _ => None,
        };
        params.map_or(Kept::Changes, |params| self.received(params, 0, entry, seen))
    }

    fn received(&self, params: &FormalParameters, at: usize, value: &Val, seen: &mut HashSet<SymbolId>) -> Kept {
        match params.items.get(at) {
            Some(parameter) => self.named(&parameter.pattern, value, seen),
            None if params.rest.is_none() => Kept::Same,
            None => Kept::Changes,
        }
    }

    /// `z.object({...})`, whatever is called on it, or a name for that.
    fn is_schema(&self, expression: &Expression, left: usize) -> bool {
        match expression.get_inner_expression() {
            Expression::Identifier(name) if left > 0 => self
                .module
                .initializer(name)
                .is_some_and(|initial| self.is_schema(initial, left - 1)),
            Expression::CallExpression(call) => {
                member(&call.callee).is_some_and(|(object, _)| self.is_zod(object) || self.is_schema(object, left))
            }
            _ => false,
        }
    }

    /// The object is an argument of a call.
    fn handed(&self, call: &CallExpression<'b>, own: Span, value: &Val, seen: &mut HashSet<SymbolId>) -> Kept {
        if let Some((object, name)) = member(&call.callee) {
            let global = match object.get_inner_expression() {
                Expression::Identifier(global) if self.module.symbol(global).is_none() => global.name.as_str(),
                _ => "",
            };
            return match (global, name.as_str()) {
                ("JSON" | "console", _) | ("Array", "isArray") => Kept::Same,
                ("Object", "keys") => Kept::Same,
                ("Object", "values" | "entries" | "freeze") | ("Array", "from") => inner_kept(value),
                _ if self.is_zod(object) || CHECKS.contains(&name.as_str()) && self.is_schema(object, MAX_DEPTH) => {
                    Kept::Same
                }
                _ => Kept::Changes,
            };
        }
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return Kept::Changes;
        };
        let at = call
            .arguments
            .iter()
            .position(|each: &Argument| each.span().contains_inclusive(own));
        let (Some(at), Some(symbol)) = (at, self.module.symbol(callee)) else {
            return if COPIES.contains(&callee.name.as_str()) {
                inner_kept(value)
            } else {
                Kept::Changes
            };
        };
        match self.module.declaration(symbol) {
            AstKind::Function(function) => self.received(&function.params, at, value, seen),
            _ => match self.module.initializer(callee).map(Expression::get_inner_expression) {
                Some(Expression::ArrowFunctionExpression(arrow)) => self.received(&arrow.params, at, value, seen),
                Some(Expression::FunctionExpression(function)) => self.received(&function.params, at, value, seen),
                _ => Kept::Changes,
            },
        }
    }
}

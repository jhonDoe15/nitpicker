use super::day::Day;
use super::{Dates, Origin, Start};
use crate::typescript::failures::calls::view::{View, argument, method, view};
use crate::typescript::skipped_month::names::{self, Said};
use crate::typescript::skipped_month::paths::apart;
use crate::typescript::skipped_month::place::{Held, Place};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameter, IdentifierReference, TSType, TSTypeName,
    VariableDeclarator,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const STATES: [&str; 2] = ["useState", "createSignal"];

pub fn called<'b>(call: &'b CallExpression<'b>) -> Option<&'b str> {
    match view(&call.callee) {
        View::Name(name) => Some(name.name.as_str()),
        View::Member(_) => method(call).map(|(_, name)| name),
        _ => None,
    }
}

pub fn holds<'b>(value: Option<&'b Expression<'b>>, makers: &[&str]) -> Option<&'b CallExpression<'b>> {
    match view(value?) {
        View::Call(call) if called(call).is_some_and(|name| makers.contains(&name)) => Some(call),
        _ => None,
    }
}

fn symbol_of(pattern: Option<&BindingPattern>) -> Option<SymbolId> {
    pattern?.get_binding_identifier()?.symbol_id.get()
}

pub fn state(variable: &VariableDeclarator) -> Option<(SymbolId, Option<SymbolId>)> {
    let BindingPattern::ArrayPattern(pair) = &variable.id else {
        return None;
    };
    let element = |index: usize| symbol_of(pair.elements.get(index).and_then(Option::as_ref));
    Some((element(0)?, element(1)))
}

impl<'b> Dates<'_, 'b> {
    pub fn name(&self, name: &'b IdentifierReference<'b>) -> Origin {
        let Some(symbol) = self.nodes.symbol(name) else {
            return Origin::named(name.name.as_str()).unseen();
        };
        let mut origin = self.variable(symbol);
        let at = name.node_id.get();
        let place = Place::variable(symbol);
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let is_outer = self.nodes.function(declared) != self.nodes.function(at);
        let is_state = origin.held.as_ref().is_some_and(|held| held.place == place);
        if is_outer && !is_state && self.nodes.declarator(symbol).is_some() {
            origin.held = Some(Held {
                place: place.clone(),
                setter: None,
            });
        }
        self.after_days(origin, &place, at)
    }

    pub fn variable(&self, symbol: SymbolId) -> Origin {
        if let Some(known) = self.variables.borrow().get(&symbol) {
            return known.clone();
        }
        self.variables.borrow_mut().insert(symbol, Origin::plain(Start::Unset));
        let found = self.declared(symbol);
        self.variables.borrow_mut().insert(symbol, found.clone());
        found
    }

    fn declared(&self, symbol: SymbolId) -> Origin {
        let name = self.nodes.semantic.scoping().symbol_name(symbol);
        let own = match self.nodes.declaration(symbol) {
            AstKind::VariableDeclarator(variable) => match &variable.id {
                BindingPattern::BindingIdentifier(_) => variable
                    .init
                    .as_ref()
                    .map_or(Origin::plain(Start::Unset), |value| self.origin(value)),
                BindingPattern::ArrayPattern(_) => {
                    let made = holds(variable.init.as_ref(), &STATES).zip(state(variable));
                    match made.filter(|(_, (value, _))| *value == symbol) {
                        Some((call, (value, setter))) => return self.state(call, value, setter),
                        None => Origin::named(name).unseen(),
                    }
                }
                _ => Origin::named(name),
            },
            AstKind::FormalParameter(parameter) => self.parameter(symbol, parameter),
            _ => return Origin::named(name).unseen(),
        };
        let written = self.nodes.uses(symbol).filter_map(|used| self.written(used));
        let all = written.fold(own, |all, value| all.or(self.origin(value)));
        match (all.start, names::start(name)) {
            (Start::Unset, _) => Origin::named(name),
            (Start::Any | Start::Hidden, Said::First) => Origin {
                start: Start::First,
                ..all
            },
            _ => all,
        }
    }

    pub fn written(&self, used: NodeId) -> Option<&'b Expression<'b>> {
        let here = self.nodes.semantic.nodes().kind(used).span();
        match self.nodes.above(used).1 {
            AstKind::AssignmentExpression(set) if set.left.span() == here => Some(&set.right),
            _ => None,
        }
    }

    fn parameter(&self, symbol: SymbolId, parameter: &'b FormalParameter<'b>) -> Origin {
        let name = self.nodes.semantic.scoping().symbol_name(symbol);
        if !matches!(parameter.pattern, BindingPattern::BindingIdentifier(_)) {
            return Origin::named(name);
        }
        if let Some(found) = self.updated(parameter) {
            return found;
        }
        let given = match &parameter.initializer {
            Some(value) => self.origin(value),
            None if name == "day" && is_typed_date(parameter) => Origin::plain(Start::Any),
            None => Origin::named(name),
        };
        Origin {
            param: Some(symbol),
            held: None,
            ..given
        }
    }

    pub fn after_days(&self, origin: Origin, place: &Place, at: NodeId) -> Origin {
        if matches!(origin.start, Start::Hidden) && origin.held.is_none() {
            return origin;
        }
        let start = |id: NodeId| self.nodes.semantic.nodes().kind(id).span().start;
        let mut sets: Vec<(u32, NodeId, &'b Expression<'b>)> = place
            .uses(self.nodes, at)
            .into_iter()
            .filter_map(|used| self.day_set(used))
            .map(|(call, day)| (start(call), call, day))
            .collect();
        sets.sort_by_key(|(start, ..)| *start);
        let mut origin = origin;
        for (_, call, day) in sets {
            let same = self.nodes.function(call) == self.nodes.function(at)
                || self
                    .nodes
                    .semantic
                    .nodes()
                    .ancestor_ids(at)
                    .any(|above| Some(above) == self.nodes.function(call));
            let is_before = start(call) < start(at) && !apart(self.nodes, call, at);
            if same && !is_before {
                continue;
            }
            match self.day(day, 0) {
                Day::Small => origin.start = Start::First,
                _ if !same => {}
                Day::Own(_) => {}
                Day::Late => origin.start = Start::Any,
                Day::Counted(_) => origin = origin.moved(),
                Day::Zero | Day::Before | Day::Chosen => origin.start = Start::Hidden,
            }
        }
        origin
    }

    pub fn day_set(&self, used: NodeId) -> Option<(NodeId, &'b Expression<'b>)> {
        let (member, above) = self.nodes.above(used);
        let AstKind::StaticMemberExpression(found) = above else {
            return None;
        };
        if !found
            .object
            .span()
            .contains_inclusive(self.nodes.semantic.nodes().kind(used).span())
        {
            return None;
        }
        let (id, AstKind::CallExpression(call)) = self.nodes.above(member) else {
            return None;
        };
        if !call.callee.span().contains_inclusive(found.span) {
            return None;
        }
        let index = match found.property.name.as_str() {
            "setDate" | "setUTCDate" => 0,
            "setMonth" | "setUTCMonth" => 1,
            "setFullYear" | "setUTCFullYear" => 2,
            _ => return None,
        };
        argument(call, index).map(|day| (id, day))
    }
}

fn is_typed_date(parameter: &FormalParameter) -> bool {
    let found = parameter
        .type_annotation
        .as_ref()
        .map(|annotation| &annotation.type_annotation);
    matches!(found, Some(TSType::TSTypeReference(reference))
        if matches!(&reference.type_name, TSTypeName::IdentifierReference(name) if name.name == "Date"))
}

use super::day::Day;
use super::{Dates, Origin, Start};
use crate::typescript::failures::calls::view::{View, argument, method, view};
use crate::typescript::skipped_month::names::{self, Said};
use crate::typescript::skipped_month::paths::apart;
use crate::typescript::skipped_month::place::{Held, Place, class_around};
use crate::typescript::unrounded_cents::known::schema::key_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, CallExpression, ClassElement, Expression, FormalParameter, IdentifierReference, MemberExpression,
    VariableDeclarator,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const STATES: [&str; 2] = ["useState", "createSignal"];
const BOXES: [&str; 6] = ["ref", "shallowRef", "useRef", "signal", "writable", "useSignal"];
const EFFECTS: [&str; 4] = ["useEffect", "useLayoutEffect", "onMounted", "onMount"];

pub fn called<'b>(call: &'b CallExpression<'b>) -> Option<&'b str> {
    match view(&call.callee) {
        View::Name(name) => Some(name.name.as_str()),
        View::Member(_) => method(call).map(|(_, name)| name),
        _ => None,
    }
}

fn holds<'b>(value: Option<&'b Expression<'b>>, makers: &[&str]) -> Option<&'b CallExpression<'b>> {
    match view(value?) {
        View::Call(call) if called(call).is_some_and(|name| makers.contains(&name)) => Some(call),
        _ => None,
    }
}

fn symbol_of(pattern: Option<&BindingPattern>) -> Option<SymbolId> {
    pattern?.get_binding_identifier()?.symbol_id.get()
}

fn state(variable: &VariableDeclarator) -> Option<(SymbolId, Option<SymbolId>)> {
    let BindingPattern::ArrayPattern(pair) = &variable.id else { return None };
    let element = |index: usize| symbol_of(pair.elements.get(index).and_then(Option::as_ref));
    Some((element(0)?, element(1)))
}

impl<'b> Dates<'_, 'b> {
    pub fn name(&self, name: &'b IdentifierReference<'b>) -> Origin {
        let Some(symbol) = self.nodes.symbol(name) else { return Origin::named(name.name.as_str()).unseen() };
        let mut origin = self.variable(symbol);
        let at = name.node_id.get();
        let place = Place::variable(symbol);
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let is_outer = self.nodes.function(declared) != self.nodes.function(at);
        let is_state = origin.held.as_ref().is_some_and(|held| held.place == place);
        if is_outer && !is_state && self.nodes.declarator(symbol).is_some() {
            origin.held = Some(Held { place: place.clone(), setter: None });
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
                BindingPattern::BindingIdentifier(_) => {
                    variable.init.as_ref().map_or(Origin::plain(Start::Unset), |value| self.origin(value))
                }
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
            (Start::Any | Start::Hidden, Said::First) => Origin { start: Start::First, ..all },
            _ => all,
        }
    }

    fn written(&self, used: NodeId) -> Option<&'b Expression<'b>> {
        let here = self.nodes.semantic.nodes().kind(used).span();
        match self.nodes.above(used).1 {
            AstKind::AssignmentExpression(set) if set.left.span() == here => Some(&set.right),
            _ => None,
        }
    }

    fn state(&self, call: &'b CallExpression<'b>, value: SymbolId, setter: Option<SymbolId>) -> Origin {
        let mut origin = self.initial(call);
        let filled = setter.is_some_and(|setter| {
            self.nodes.uses(setter).any(|used| {
                let (_, above) = self.nodes.above(used);
                let AstKind::CallExpression(set) = above else { return false };
                let nodes = self.nodes.semantic.nodes();
                let on_start = nodes.ancestor_kinds(used).any(|kind| {
                    matches!(kind, AstKind::CallExpression(call)
                        if called(call).is_some_and(|name| EFFECTS.contains(&name)))
                });
                on_start && argument(set, 0).is_some_and(|value| self.origin(value).start == Start::First)
            })
        });
        if filled {
            origin.start = Start::Hidden;
        }
        origin.held = Some(Held { place: Place::variable(value), setter });
        origin
    }

    fn initial(&self, call: &'b CallExpression<'b>) -> Origin {
        let Some(value) = argument(call, 0) else { return Origin::plain(Start::Hidden) };
        match value.get_inner_expression() {
            Expression::ArrowFunctionExpression(function) => self.returned(function.node_id.get()),
            Expression::FunctionExpression(function) => self.returned(function.node_id.get()),
            value => self.origin(value),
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
            None => Origin::named(name),
        };
        Origin { param: Some(symbol), held: None, ..given }
    }

    fn updated(&self, parameter: &'b FormalParameter<'b>) -> Option<Origin> {
        let function = self.nodes.function(parameter.node_id.get())?;
        let here = self.nodes.semantic.nodes().kind(function).span();
        let (_, AstKind::CallExpression(call)) = self.nodes.above(function) else { return None };
        if argument(call, 0)?.get_inner_expression().span() != here {
            return None;
        }
        match view(&call.callee) {
            View::Name(name) => {
                let setter = self.nodes.symbol(name)?;
                let (value, second) = state(self.nodes.declarator(setter)?)?;
                (second == Some(setter)).then(|| self.variable(value))
            }
            View::Member(_) => match method(call)? {
                (object, "update") => self.signal(object),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn signal(&self, signal: &'b Expression<'b>) -> Option<Origin> {
        let place = Place::of(self.nodes, signal)?;
        let made = match (place.root, place.path.as_slice()) {
            (Some(symbol), []) => {
                if let Some((value, setter)) = state(self.nodes.declarator(symbol)?) {
                    return (value == symbol && setter != Some(symbol)).then(|| self.variable(symbol));
                }
                self.nodes.declarator(symbol)?.init.as_ref()
            }
            (None, [field]) => self.property(field, node_of(signal)?),
            _ => None,
        };
        let call = holds(made, &BOXES)?;
        Some(Origin { held: Some(Held { place, setter: None }), ..self.initial(call) })
    }

    fn property(&self, field: &str, near: NodeId) -> Option<&'b Expression<'b>> {
        let AstKind::Class(class) = self.nodes.semantic.nodes().kind(class_around(self.nodes, near)?) else {
            return None;
        };
        class.body.body.iter().find_map(|element| match element {
            ClassElement::PropertyDefinition(property) if key_name(&property.key).is_some_and(|key| key == field) => {
                property.value.as_ref()
            }
            _ => None,
        })
    }

    pub fn kept(&self, place: &Place, member: &'b MemberExpression<'b>) -> Option<Origin> {
        let at = member_node(member);
        let origin = match (place.root, place.path.as_slice()) {
            (Some(symbol), [only]) if only == "value" || only == "current" => {
                let call = holds(self.nodes.declarator(symbol)?.init.as_ref(), &BOXES)?;
                self.initial(call)
            }
            (None, [field]) => self.field(field, place, at)?,
            _ => return None,
        };
        let held = Some(Held { place: place.clone(), setter: None });
        Some(self.after_days(Origin { held, ..origin }, place, at))
    }

    fn field(&self, field: &str, place: &Place, at: NodeId) -> Option<Origin> {
        if let Some(value) = self.property(field, at) {
            return Some(self.origin(value));
        }
        let uses = place.uses(self.nodes, at);
        let start = uses[..].iter().filter(|used| self.is_in_constructor(**used)).find_map(|used| self.written(*used));
        start.map(|value| self.origin(value))
    }

    fn is_in_constructor(&self, used: NodeId) -> bool {
        self.nodes.semantic.nodes().ancestor_kinds(used).any(|kind| {
            matches!(kind, AstKind::MethodDefinition(method) if method.kind.is_constructor())
        })
    }

    fn after_days(&self, origin: Origin, place: &Place, at: NodeId) -> Origin {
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
                || self.nodes.semantic.nodes().ancestor_ids(at).any(|above| Some(above) == self.nodes.function(call));
            let is_before = start(call) < start(at) && !apart(self.nodes, call, at);
            if same && !is_before {
                continue;
            }
            match self.day(day, 0) {
                Day::Small => origin.start = Start::First,
                _ if !same => {}
                Day::Own(_) => {}
                Day::Counted(_) => origin = origin.moved(),
                Day::Zero | Day::Before | Day::Chosen => origin.start = Start::Hidden,
            }
        }
        origin
    }

    pub fn day_set(&self, used: NodeId) -> Option<(NodeId, &'b Expression<'b>)> {
        let (member, above) = self.nodes.above(used);
        let AstKind::StaticMemberExpression(found) = above else { return None };
        if !found.object.span().contains_inclusive(self.nodes.semantic.nodes().kind(used).span()) {
            return None;
        }
        let (id, AstKind::CallExpression(call)) = self.nodes.above(member) else { return None };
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

fn member_node(member: &MemberExpression) -> NodeId {
    match member {
        MemberExpression::StaticMemberExpression(member) => member.node_id.get(),
        MemberExpression::ComputedMemberExpression(member) => member.node_id.get(),
        MemberExpression::PrivateFieldExpression(member) => member.node_id.get(),
    }
}

fn node_of<'b>(expression: &'b Expression<'b>) -> Option<NodeId> {
    match view(expression) {
        View::Member(member) => Some(member_node(member)),
        View::Name(name) => Some(name.node_id.get()),
        _ => None,
    }
}

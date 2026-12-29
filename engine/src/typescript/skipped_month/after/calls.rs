use super::Walk;
use super::compared::is_comparison;
use super::shown::{self, Shown};
use crate::typescript::failures::calls::view::{View, method, view};
use crate::typescript::skipped_month::place::Place;
use crate::typescript::skipped_month::start::day::Day;
use crate::typescript::skipped_month::start::variable::called;
use crate::typescript::skipped_month::step::is_date;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentExpression, CallExpression, NewExpression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const RUN_AT_ONCE: [&str; 2] = ["useMemo", "computed"];
const TEXTS: [&str; 6] = ["format", "iso", "string", "text", "str", "fmt"];

impl<'b> Walk<'_, '_, 'b> {
    pub fn method(&mut self, id: NodeId, call: &'b CallExpression<'b>, name: &str) {
        match name {
            "getMonth" | "getUTCMonth" => self.month_read(id),
            "getDate" | "getUTCDate" => self.day_read(id),
            "getDay" | "getUTCDay" => self.after.day = true,
            "setDate" | "setUTCDate" => self.day_set(id, call, 0),
            "setMonth" | "setUTCMonth" => self.day_set(id, call, 1),
            "setFullYear" | "setUTCFullYear" => self.day_set(id, call, 2),
            "toLocaleDateString" | "toLocaleString" => {
                let shown = shown::by_locale(self.dates.nodes, call);
                self.show(id, shown);
            }
            "toDateString" | "toString" | "toUTCString" | "toLocaleTimeString" => self.show(id, Shown::Whole),
            "format" => {
                let shown = shown::by_function(call).unwrap_or(Shown::Whole);
                self.show(id, shown);
            }
            "startOf" | "endOf" if shown::is_month_unit(call) => self.after.strong = true,
            "slice" | "substring" | "substr" if shown::cuts_to_month(call) => self.after.strong = true,
            "slice" | "substring" | "substr" | "split" | "replace" => self.show(id, Shown::Whole),
            "toISOString" | "toJSON" if !self.is_cut(id) => self.show(id, Shown::Whole),
            "getTime" | "valueOf" | "toISOString" | "toJSON" | "toDate" | "setHours" | "setUTCHours" | "clone" => {
                self.up(id);
            }
            _ => {}
        }
    }

    fn is_cut(&self, id: NodeId) -> bool {
        let (_, above) = self.dates.nodes.above(id);
        matches!(above, AstKind::StaticMemberExpression(member)
            if ["slice", "substring", "substr"].contains(&member.property.name.as_str()))
    }

    pub fn made(&mut self, id: NodeId, new: &'b NewExpression<'b>) {
        if is_date(self.dates.nodes, &new.callee) && new.arguments.len() == 1 {
            self.up(id);
        } else {
            self.after.escaped = true;
        }
    }

    pub fn call(&mut self, id: NodeId, call: &'b CallExpression<'b>, here: Span) {
        if call.callee.span().contains_inclusive(here) {
            if call.arguments.is_empty() {
                self.up(id);
            }
            return;
        }
        if self.is_kept_by(call) {
            self.after.held = true;
            let name = self.held.and_then(|held| self.last_name(&held.place));
            self.after.names.extend(name);
            return;
        }
        if let Some((formatter, "format" | "formatToParts")) = method(call)
            && let Some(shown) = shown::by_formatter(self.dates.nodes, formatter)
        {
            return self.show(id, shown);
        }
        let name = called(call).unwrap_or_default();
        if is_comparison(name) {
            self.after.rough = true;
        } else if ["isNaN", "log", "error", "warn", "debug", "info"].contains(&name) {
        } else if name == "getDate" || name == "getDay" {
            self.after.day = true;
        } else if name == "dayjs" || name == "moment" || name == "Number" {
            self.up(id);
        } else if let Some(function) = self.function(call) {
            self.enter(id, function, call, here);
        } else if let Some(shown) = shown::by_function(call) {
            self.show(id, shown);
        } else if self.is_given_day(call, here) {
            self.after.corrected = true;
        } else if words(name).iter().any(|word| TEXTS.contains(&word.as_str())) {
            self.show(id, Shown::Whole);
        } else {
            self.after.escaped = true;
        }
    }

    fn last_name(&self, place: &Place) -> Option<String> {
        let variable = place.root.filter(|_| place.path.is_empty());
        let name = variable.map(|symbol| self.dates.nodes.semantic.scoping().symbol_name(symbol).to_string());
        name.or_else(|| place.path.last().cloned())
    }

    fn is_kept_by(&self, call: &'b CallExpression<'b>) -> bool {
        let Some(held) = self.held else { return false };
        match view(&call.callee) {
            View::Name(name) => held.setter.is_some() && self.dates.nodes.symbol(name) == held.setter,
            _ => method(call).is_some_and(|(object, name)| {
                name == "set" && Place::of(self.dates.nodes, object).as_ref() == Some(&held.place)
            }),
        }
    }

    fn function(&self, call: &'b CallExpression<'b>) -> Option<NodeId> {
        match view(&call.callee) {
            View::Name(name) => self.dates.function_of(self.dates.nodes.symbol(name)?),
            _ => None,
        }
    }

    fn enter(&mut self, id: NodeId, function: NodeId, call: &'b CallExpression<'b>, here: Span) {
        let index = call
            .arguments
            .iter()
            .position(|argument| argument.span().contains_inclusive(here));
        let params = match self.dates.nodes.semantic.nodes().kind(function) {
            AstKind::Function(found) => &found.params,
            AstKind::ArrowFunctionExpression(found) => &found.params,
            _ => return,
        };
        let param = index.and_then(|index| params.items.get(index));
        let symbol = param.and_then(|param| param.pattern.get_binding_identifier()?.symbol_id.get());
        match symbol {
            Some(symbol) => {
                self.entered.insert(function, id);
                self.variable(symbol);
                self.entered.remove(&function);
            }
            None => self.after.escaped = true,
        }
    }

    pub fn variable(&mut self, symbol: SymbolId) {
        if !self.followed.insert(symbol) {
            return;
        }
        let uses: Vec<NodeId> = self.dates.nodes.uses(symbol).collect();
        let set = uses
            .iter()
            .filter_map(|used| self.dates.day_set(*used))
            .map(|(_, day)| self.dates.day(day, 0));
        let mut is_set = false;
        for day in set {
            match day {
                Day::Own(_) | Day::Counted(_) => {}
                Day::Small => {
                    self.after.strong = true;
                    is_set = true;
                }
                _ => is_set = true,
            }
        }
        if is_set {
            return;
        }
        for used in uses {
            self.up(used);
        }
    }

    pub fn assigned(&mut self, id: NodeId, set: &'b AssignmentExpression<'b>) {
        let place = Place::of_target(self.dates.nodes, &set.left);
        if let (Some(held), Some(place)) = (self.held, &place)
            && held.place == *place
        {
            self.after.held = true;
            self.after.names.extend(self.last_name(place));
            if !place.is_variable() {
                self.after.saved.push(set.span);
            }
            return;
        }
        match place {
            Some(place) if place.is_variable() => {
                if let Some(symbol) = place.root {
                    let name = self.dates.nodes.semantic.scoping().symbol_name(symbol).to_string();
                    self.after.names.push(name);
                    self.variable(symbol);
                }
            }
            Some(place) => {
                self.after.names.extend(place.path.last().cloned());
                self.after.saved.push(set.span);
                self.after.escaped = true;
            }
            None => self.after.escaped = true,
        }
        self.up(id);
    }

    pub fn gives(&mut self, function: NodeId) {
        if let Some(call) = self.entered.get(&function).copied() {
            self.up(call);
            return;
        }
        let (above_id, above) = self.dates.nodes.above(function);
        let kind = self.dates.nodes.semantic.nodes().kind(function);
        match above {
            AstKind::CallExpression(call) if call.callee.span().contains_inclusive(kind.span()) => self.up(above_id),
            AstKind::CallExpression(call) if self.updates(call) => self.after.held = true,
            AstKind::CallExpression(call) if called(call).is_some_and(|name| RUN_AT_ONCE.contains(&name)) => {
                self.up(above_id);
            }
            AstKind::CallExpression(_) => self.after.escaped = true,
            _ => {
                self.after.escaped = true;
                self.after.returned = true;
                self.after.names.extend(self.dates.function_name(function));
            }
        }
    }

    fn updates(&self, call: &'b CallExpression<'b>) -> bool {
        self.is_kept_by(call)
            || self.held.is_some_and(|held| {
                method(call).is_some_and(|(object, name)| {
                    name == "update" && Place::of(self.dates.nodes, object).as_ref() == Some(&held.place)
                })
            })
    }
}

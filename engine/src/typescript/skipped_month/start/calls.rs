use super::day::Day;
use super::variable::called;
use super::{Dates, Origin, Start};
use crate::typescript::failures::calls::view::{View, argument, literal, method, view};
use crate::typescript::skipped_month::names;
use crate::typescript::skipped_month::place::Place;
use crate::typescript::skipped_month::step::{is_date, is_utc_date};
use crate::typescript::unrounded_cents::known::schema::key_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const SAME_DAY: [&str; 20] = [
    "getTime",
    "valueOf",
    "toISOString",
    "toJSON",
    "toString",
    "toUTCString",
    "toDateString",
    "setHours",
    "setMinutes",
    "setSeconds",
    "setMilliseconds",
    "setUTCHours",
    "setUTCMinutes",
    "setUTCSeconds",
    "setUTCMilliseconds",
    "setTime",
    "trim",
    "slice",
    "substring",
    "split",
];
const COPIES: [&str; 9] = [
    "parseISO",
    "toDate",
    "startOfDay",
    "endOfDay",
    "structuredClone",
    "String",
    "Number",
    "cloneDate",
    "$state",
];
const TODAY: [&str; 3] = ["startOfToday", "endOfToday", "Date"];
const LIBRARIES: [&str; 3] = ["dayjs", "moment", "DateTime"];
const MONTH_UNITS: [&str; 8] = ["month", "months", "M", "year", "years", "y", "quarter", "Q"];

impl<'b> Dates<'_, 'b> {
    pub fn call(&self, call: &'b CallExpression<'b>) -> Origin {
        if is_utc_date(self.nodes, call) {
            return self.date(&call.arguments);
        }
        if call.arguments.is_empty()
            && let Some(found) = self.signal(&call.callee)
        {
            return found;
        }
        let Some(name) = called(call) else {
            return Origin::plain(Start::Hidden);
        };
        if let Some((object, _)) = method(call)
            && let Some(found) = self.method(call, object, name)
        {
            return found;
        }
        if let View::Name(callee) = view(&call.callee) {
            if TODAY.contains(&name) {
                return Origin::plain(Start::Today);
            }
            if let Some(function) = self.nodes.symbol(callee).and_then(|symbol| self.function_of(symbol)) {
                return self.answered(function, call);
            }
        }
        if names::makes_first(name) {
            return Origin::plain(Start::First);
        }
        match argument(call, 0) {
            Some(first) if COPIES.contains(&name) => Origin {
                held: None,
                ..self.origin(first)
            },
            Some(Expression::ArrowFunctionExpression(made)) if name == "useMemo" => self.returned(made.node_id.get()),
            _ => Origin::plain(Start::Hidden),
        }
    }

    fn method(&self, call: &'b CallExpression<'b>, object: &'b Expression<'b>, name: &str) -> Option<Origin> {
        if is_date(self.nodes, object) {
            return match name {
                "now" => Some(Origin::plain(Start::Today)),
                "parse" => argument(call, 0).map(|text| self.origin(text)),
                _ => None,
            };
        }
        let day = match name {
            "setDate" | "setUTCDate" => argument(call, 0),
            "setMonth" | "setUTCMonth" => argument(call, 1),
            "setFullYear" | "setUTCFullYear" => argument(call, 2),
            "toDate" | "toJSDate" => return Some(self.library(object)),
            "slice" | "substring" if argument(call, 1).is_some_and(is_seven) => {
                return Some(Origin::plain(Start::First));
            }
            _ if SAME_DAY.contains(&name) => return Some(self.origin(object)),
            _ => return None,
        };
        let base = self.origin(object);
        Some(match day.map(|day| self.day(day, 0)) {
            None | Some(Day::Own(_)) => base,
            Some(Day::Late) => Origin {
                start: Start::Any,
                ..base
            },
            Some(Day::Small) => Origin {
                start: Start::First,
                ..base
            },
            Some(Day::Counted(_)) => base.moved(),
            Some(_) => Origin {
                start: Start::Hidden,
                ..base
            },
        })
    }

    fn library(&self, object: &'b Expression<'b>) -> Origin {
        let mut at = object;
        while let View::Call(call) = view(at) {
            let Some(name) = called(call) else { break };
            match method(call) {
                Some((_, "startOf")) => {
                    let unit = argument(call, 0).and_then(literal).unwrap_or_default();
                    if MONTH_UNITS.contains(&unit.as_str()) {
                        return Origin::plain(Start::First);
                    }
                }
                Some((_, "now" | "local")) => return Origin::plain(Start::Today),
                Some((_, "add" | "subtract" | "plus" | "minus" | "tz" | "utc" | "clone" | "toUTC" | "toLocal")) => {}
                Some(_) => break,
                None if !LIBRARIES.contains(&name) => break,
                None => {
                    let first = argument(call, 0);
                    return first.map_or(Origin::plain(Start::Today), |first| self.origin(first).moved());
                }
            }
            let Some((object, _)) = method(call) else { break };
            at = object;
        }
        Origin::plain(Start::Hidden)
    }

    pub fn function_of(&self, symbol: SymbolId) -> Option<NodeId> {
        match self.nodes.declaration(symbol) {
            AstKind::Function(_) => Some(self.nodes.semantic.scoping().symbol_declaration(symbol)),
            AstKind::VariableDeclarator(variable) => match variable.init.as_ref()?.get_inner_expression() {
                Expression::ArrowFunctionExpression(function) => Some(function.node_id.get()),
                Expression::FunctionExpression(function) => Some(function.node_id.get()),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn function_name(&self, function: NodeId) -> Option<String> {
        let own = match self.nodes.semantic.nodes().kind(function) {
            AstKind::Function(found) => found.id.as_ref().map(|name| name.name.to_string()),
            _ => None,
        };
        own.or_else(|| match self.nodes.above(function).1 {
            AstKind::VariableDeclarator(variable) => {
                variable.id.get_binding_identifier().map(|name| name.name.to_string())
            }
            AstKind::MethodDefinition(method) => key_name(&method.key),
            AstKind::PropertyDefinition(property) => key_name(&property.key),
            AstKind::ObjectProperty(property) => key_name(&property.key),
            AstKind::AssignmentExpression(set) => {
                Place::of_target(self.nodes, &set.left).and_then(|place| place.path.last().cloned())
            }
            AstKind::CallExpression(call) if called(call) == Some("useCallback") => {
                match self.nodes.above(self.nodes.above(function).0).1 {
                    AstKind::VariableDeclarator(variable) => {
                        variable.id.get_binding_identifier().map(|name| name.name.to_string())
                    }
                    _ => None,
                }
            }
            _ => None,
        })
    }

    fn answered(&self, function: NodeId, call: &'b CallExpression<'b>) -> Origin {
        let answer = self.returned(function);
        if answer.param.is_none() {
            return Origin { held: None, ..answer };
        }
        let given = call.arguments.iter().filter_map(|argument| argument.as_expression());
        let is_first = given.into_iter().any(|value| self.origin(value).start == Start::First);
        Origin::plain(if is_first { Start::Hidden } else { answer.start })
    }

    pub fn returned(&self, function: NodeId) -> Origin {
        if let Some(known) = self.functions.borrow().get(&function) {
            return known.clone();
        }
        self.functions
            .borrow_mut()
            .insert(function, Origin::plain(Start::Unset));
        let kind = self.nodes.semantic.nodes().kind(function);
        let short = match kind {
            AstKind::ArrowFunctionExpression(arrow) => arrow.get_expression(),
            _ => None,
        };
        let found = match short {
            Some(value) => self.origin(value),
            None => {
                let returns = self.nodes.within(kind.span()).filter_map(|(id, kind)| match kind {
                    AstKind::ReturnStatement(found) if self.nodes.function(id) == Some(function) => {
                        found.argument.as_ref()
                    }
                    _ => None,
                });
                returns.fold(Origin::plain(Start::Unset), |all, value| all.or(self.origin(value)))
            }
        };
        self.functions.borrow_mut().insert(function, found.clone());
        found
    }
}

fn is_seven(expression: &Expression) -> bool {
    matches!(expression.get_inner_expression(), Expression::NumericLiteral(number) if number.value == 7.0)
}

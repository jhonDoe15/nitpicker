use crate::typescript::failures::calls::view::{View, argument, literal, options, property, view};
use crate::typescript::skipped_month::start::variable::called;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::ast::{CallExpression, Expression, ObjectExpression};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shown {
    Month,
    Whole,
    Other,
}

const LIBRARY_MONTHS: [&str; 7] = [
    "startOfMonth",
    "endOfMonth",
    "getMonth",
    "getDaysInMonth",
    "isSameMonth",
    "lastDayOfMonth",
    "getQuarter",
];

fn is_set(object: &ObjectExpression, name: &str) -> bool {
    property(object, name).is_some()
}

fn of_options(object: &ObjectExpression) -> Shown {
    let whole = ["day", "dateStyle", "weekday", "hour", "timeStyle"]
        .iter()
        .any(|name| is_set(object, name));
    match (whole, is_set(object, "month")) {
        (true, _) => Shown::Whole,
        (false, true) => Shown::Month,
        (false, false) if is_set(object, "year") => Shown::Other,
        (false, false) => Shown::Whole,
    }
}

fn object_of<'b>(nodes: &Nodes<'b>, value: &'b Expression<'b>) -> Option<&'b ObjectExpression<'b>> {
    match value.get_inner_expression() {
        Expression::ObjectExpression(object) => Some(object),
        Expression::Identifier(name) => match nodes.initializer(name)?.get_inner_expression() {
            Expression::ObjectExpression(object) => Some(object),
            _ => None,
        },
        _ => None,
    }
}

pub fn by_locale<'b>(nodes: &Nodes<'b>, call: &'b CallExpression<'b>) -> Shown {
    match argument(call, 1) {
        None => Shown::Whole,
        Some(options) => object_of(nodes, options).map_or(Shown::Whole, of_options),
    }
}

pub fn by_formatter<'b>(nodes: &Nodes<'b>, formatter: &'b Expression<'b>) -> Option<Shown> {
    let made = match view(formatter) {
        View::Name(name) => nodes.initializer(name)?,
        _ => formatter,
    };
    let (callee, options) = match made.get_inner_expression() {
        Expression::NewExpression(new) => (&new.callee, new.arguments.get(1)),
        Expression::CallExpression(call) => (&call.callee, call.arguments.get(1)),
        _ => return None,
    };
    let is_intl = matches!(view(callee), View::Member(member)
        if crate::typescript::failures::calls::view::member_name(member) == Some("DateTimeFormat"));
    let options = options.and_then(|options| object_of(nodes, options.as_expression()?));
    is_intl.then(|| options.map_or(Shown::Whole, of_options))
}

pub fn by_pattern(text: &str) -> Option<Shown> {
    let mut quoted = None;
    let plain: String = text
        .chars()
        .filter(|letter| match (quoted, letter) {
            (None, '\'') => {
                quoted = Some('\'');
                false
            }
            (None, '[') => {
                quoted = Some(']');
                false
            }
            (Some(end), letter) if *letter == end => {
                quoted = None;
                false
            }
            (quoted, _) => quoted.is_none(),
        })
        .collect();
    let is_pattern = plain.contains(['M', 'L', 'Y', 'y', 'D', 'd'])
        && !plain
            .contains(|letter: char| letter.is_alphabetic() && !"MLYyDdHhmsSaAZzPpEeQqoTwWkKiIuxXG".contains(letter));
    if !is_pattern {
        return None;
    }
    if plain.contains(['D', 'd', 'P', 'E', 'e', 'w', 'W', 'H', 'h']) || plain == "L" || plain == "LL" {
        return Some(Shown::Whole);
    }
    Some(if plain.contains(['M', 'L']) {
        Shown::Month
    } else {
        Shown::Other
    })
}

pub fn by_function(call: &CallExpression) -> Option<Shown> {
    let name = called(call)?;
    if LIBRARY_MONTHS.contains(&name) {
        return Some(Shown::Month);
    }
    if options(call).any(|object| is_set(object, "month")) {
        return options(call).map(of_options).next();
    }
    (0..call.arguments.len())
        .filter_map(|index| argument(call, index).and_then(literal))
        .find_map(|text| by_pattern(&text))
}

fn number(call: &CallExpression, index: usize) -> Option<f64> {
    match argument(call, index)?.get_inner_expression() {
        Expression::NumericLiteral(number) => Some(number.value),
        _ => None,
    }
}

pub fn cuts_to_month(call: &CallExpression) -> bool {
    number(call, 0) == Some(0.0) && number(call, 1) == Some(7.0)
}

pub fn is_month_unit(call: &CallExpression) -> bool {
    argument(call, 0)
        .and_then(literal)
        .is_some_and(|unit| ["month", "M", "quarter", "year"].contains(&unit.as_str()))
}

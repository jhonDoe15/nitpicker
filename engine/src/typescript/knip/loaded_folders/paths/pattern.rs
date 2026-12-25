//! The endings that a glob pattern, a regular expression or a condition leaves to a file name.
use super::module::{Function, Module};
use super::text::is_data;
use oxc_ast::ast::{Argument, Expression};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator};

const MAX_ALTERNATIVES: usize = 64;

/// The patterns that the first `{a,b}` of a pattern stands for, and so on for the next ones.
pub fn alternatives(pattern: &str) -> Vec<String> {
    let mut done = Vec::new();
    let mut waiting = vec![pattern.to_string()];
    while let Some(next) = waiting.pop() {
        let choices = (done.len() + waiting.len() < MAX_ALTERNATIVES)
            .then(|| split(&next))
            .flatten();
        match choices {
            Some(choices) => waiting.extend(choices),
            None => done.push(next),
        }
    }
    done
}

fn split(pattern: &str) -> Option<Vec<String>> {
    let open = pattern.find('{')?;
    let (mut depth, mut from, mut parts) = (0, open + 1, Vec::new());
    for (at, letter) in pattern.char_indices().skip_while(|(at, _)| *at < open) {
        match letter {
            '{' => depth += 1,
            ',' if depth == 1 => {
                parts.push(&pattern[from..at]);
                from = at + 1;
            }
            '}' if depth == 1 => {
                parts.push(&pattern[from..at]);
                let whole = |part: &&str| format!("{}{part}{}", &pattern[..open], &pattern[at + 1..]);
                return (parts.len() > 1).then(|| parts.iter().map(whole).collect());
            }
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The endings that `/\.(js|ts)$/` asks for; none when the pattern does not end with plain ones.
fn of_expression(expression: &Expression) -> Vec<String> {
    let Expression::RegExpLiteral(literal) = expression.get_inner_expression() else {
        return Vec::new();
    };
    let Some((_, names)) = literal
        .regex
        .pattern
        .text
        .as_str()
        .strip_suffix('$')
        .and_then(|text| text.rsplit_once("\\."))
    else {
        return Vec::new();
    };
    let names = names
        .strip_prefix('(')
        .and_then(|names| names.strip_suffix(')'))
        .unwrap_or(names);
    let names: Vec<&str> = names.trim_start_matches("?:").split('|').collect();
    let is_plain = names
        .iter()
        .all(|name| !name.is_empty() && name.chars().all(|letter| letter.is_alphanumeric()));
    names
        .iter()
        .filter(|_| is_plain)
        .map(|name| format!(".{name}"))
        .collect()
}

/// What stays of several endings: one of them when all are of files without code.
fn sole(endings: &[String]) -> Option<String> {
    endings
        .first()
        .filter(|_| endings.iter().all(|ending| is_data(ending)))
        .cloned()
}

/// The ending of files without code that a regular expression asks for.
pub fn data_ending(expression: &Expression) -> Option<String> {
    sole(&of_expression(expression))
}

fn asked(condition: &Expression) -> Vec<String> {
    match condition.get_inner_expression() {
        Expression::LogicalExpression(both) => {
            let (left, right) = (asked(&both.left), asked(&both.right));
            match both.operator {
                LogicalOperator::And if left.is_empty() => right,
                LogicalOperator::And => left,
                LogicalOperator::Or if !left.is_empty() && !right.is_empty() => [left, right].concat(),
                _ => Vec::new(),
            }
        }
        Expression::BinaryExpression(same)
            if matches!(same.operator, BinaryOperator::StrictEquality | BinaryOperator::Equality) =>
        {
            let is_extension = |side: &Expression| match side.get_inner_expression() {
                Expression::CallExpression(call) => match call.callee.get_inner_expression() {
                    Expression::StaticMemberExpression(member) => member.property.name == "extname",
                    Expression::Identifier(name) => name.name == "extname",
                    _ => false,
                },
                _ => false,
            };
            let text = if is_extension(&same.left) {
                &same.right
            } else {
                &same.left
            };
            let is_asked = is_extension(&same.left) || is_extension(&same.right);
            super::module::literal(text).filter(|_| is_asked).into_iter().collect()
        }
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
                return Vec::new();
            };
            let first = call.arguments.first().and_then(Argument::as_expression);
            match member.property.name.as_str() {
                "endsWith" => first.and_then(super::module::literal).into_iter().collect(),
                "test" => of_expression(&member.object),
                "match" => first.map(of_expression).unwrap_or_default(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

fn is_no(answer: &Expression) -> bool {
    matches!(answer.get_inner_expression(), Expression::BooleanLiteral(answer) if !answer.value)
}

/// The ending of files without code that every name has for which the function answers yes.
pub fn kept_data_ending<'b>(module: &Module<'b>, function: Function<'b>) -> Option<String> {
    let mut endings = Vec::new();
    for answer in module.answers(function).into_iter().filter(|answer| !is_no(answer)) {
        let found = asked(answer);
        sole(&found)?;
        endings.extend(found);
    }
    sole(&endings)
}

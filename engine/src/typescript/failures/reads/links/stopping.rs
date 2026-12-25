//! Functions that never return to their caller: they throw, or end the program.
use crate::typescript::failures::calls::view::{View, member_name, method, view};
use crate::typescript::nest::names::Imported;
use oxc_ast::ast::{ArrowFunctionBody, CallExpression, Expression, Function, Statement, TSType, TSTypeAnnotation};

/// Functions of SvelteKit that throw, by the name they are exported with.
const THROWN_BY_KIT: &[&str] = &["error", "redirect"];
/// Functions of Next.js and others that throw to leave the page.
const LEAVING: &[&str] = &["redirect", "permanentRedirect", "notFound", "forbidden", "unauthorized"];
const ENDING: &[&str] = &["exit", "abort"];
const PROGRAMS: &[&str] = &["process", "Deno", "Bun"];
/// Parsers of the command line, whose `error` prints and ends the program.
const COMMANDS: &[&str] = &["program", "command", "commander", "yargs", "parser", "cli"];

/// A call that everybody knows to stop the code: `process.exit(1)`, `notFound()`.
pub fn is_end(call: &CallExpression) -> bool {
    match (view(&call.callee), method(call)) {
        (View::Name(name), _) => LEAVING.contains(&name.name.as_str()),
        (_, Some((object, name))) => {
            let is_of = |known: &[&str]| match view(object) {
                View::Name(root) => known.contains(&root.name.as_str()),
                View::Member(member) => {
                    known == COMMANDS && member_name(member).is_some_and(|name| known.contains(&name))
                }
                _ => false,
            };
            (ENDING.contains(&name) && is_of(PROGRAMS)) || (name == "error" && is_of(COMMANDS))
        }
        _ => false,
    }
}

pub fn is_thrown_by_kit(import: &Imported) -> bool {
    import.source == "@sveltejs/kit" && THROWN_BY_KIT.contains(&import.name.as_str())
}

/// The ways to ask whether a parameter is empty, without spaces.
fn asks_for_nothing(name: &str, is_list: bool) -> Vec<String> {
    let counts = [".length", "?.length", ".size", "?.size"].map(|member| format!("{name}{member}"));
    let counted = counts.iter().flat_map(|count| {
        let compared = ["===0", "==0", "<1", "<=0"].map(|rest| format!("{count}{rest}"));
        compared.into_iter().chain([format!("!{count}")])
    });
    let missing = ["==null", "===null", "==undefined", "===undefined"].map(|rest| format!("{name}{rest}"));
    let missing = missing.into_iter().chain([format!("!{name}")]).filter(|_| !is_list);
    counted.chain(missing).collect()
}

/// The condition of an `if` whose code throws, from the text after `if(`.
fn thrown_on(rest: &str) -> Option<&str> {
    let (test, then) = rest.split_once("){").map_or((rest, ""), |(test, then)| (test, then));
    match rest.split_once(")throw") {
        Some((short, _)) if short.len() < test.len() => Some(short),
        _ => then
            .split('}')
            .next()
            .filter(|then| then.contains("throw"))
            .map(|_| test),
    }
}

/// The function throws when its first parameter is empty: `if (!list.length) throw ..`.
pub fn refuses(text: &str, is_list: bool) -> bool {
    let text: String = text.split_whitespace().collect();
    let Some((_, after)) = text.split_once('(') else {
        return false;
    };
    let name = after.split([',', ':', ')', '=', '?']).next().unwrap_or_default();
    let forms = asks_for_nothing(name, is_list);
    let mut tests = text
        .match_indices("if(")
        .filter_map(|(at, found)| thrown_on(&text[at + found.len()..]));
    !name.is_empty() && tests.any(|test| test.split("||").any(|part| forms.iter().any(|form| form == part)))
}

fn is_never(annotation: Option<&TSTypeAnnotation>) -> bool {
    match annotation.map(|annotation| &annotation.type_annotation) {
        Some(TSType::TSNeverKeyword(_)) => true,
        Some(TSType::TSTypeReference(promise)) => promise.type_arguments.as_ref().is_some_and(|given| {
            matches!(given.params.first(), Some(TSType::TSNeverKeyword(_))) && given.params.len() == 1
        }),
        _ => false,
    }
}

/// The last statement throws, and none before it can leave.
fn only_throws(statements: &[Statement]) -> bool {
    let Some((last, before)) = statements.split_last() else {
        return false;
    };
    let ends = match last {
        Statement::ThrowStatement(_) => true,
        Statement::ExpressionStatement(line) => {
            matches!(view(&line.expression), View::Call(call) if is_end(call))
        }
        _ => false,
    };
    let is_plain = |one: &Statement| {
        matches!(
            one,
            Statement::ExpressionStatement(_) | Statement::VariableDeclaration(_)
        )
    };
    ends && before.iter().all(is_plain)
}

pub fn never_returns(function: &Function) -> bool {
    is_never(function.return_type.as_deref())
        || function.body.as_ref().is_some_and(|body| only_throws(&body.statements))
}

pub fn stops(value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::FunctionExpression(function) => never_returns(function),
        Expression::ArrowFunctionExpression(arrow) => {
            is_never(arrow.return_type.as_deref())
                || matches!(&arrow.body, ArrowFunctionBody::FunctionBody(body) if only_throws(&body.statements))
        }
        _ => false,
    }
}

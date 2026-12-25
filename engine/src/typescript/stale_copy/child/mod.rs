//! The props a component copies into its state and never reads again.
mod cover;
mod props;
mod uses;

pub use cover::is_cover;

use crate::typescript::row_fetches::find::{Body, Callable, Module};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, Statement, VariableDeclarator};
use oxc_semantic::SymbolId;
use oxc_span::Span;
use props::Props;
use uses::Uses;

/// First words of a prop that says it is read once.
const SEEDS: [&str; 6] = ["initial", "default", "seed", "starting", "preset", "prefill"];
/// Last words of a name that says how the component looks, not what it holds.
const LOOKS: [&str; 24] = [
    "open",
    "opened",
    "expanded",
    "collapsed",
    "shown",
    "visible",
    "active",
    "tab",
    "mode",
    "browsing",
    "step",
    "steps",
    "hovered",
    "loading",
    "page",
    "hidden",
    "editing",
    "focus",
    "focused",
    "preview",
    "optimistic",
    "previous",
    "prev",
    "tick",
];

pub struct Copy {
    pub prop: String,
    pub state: String,
}

/// What a component does with its props, as far as its parents are concerned.
#[derive(Default)]
pub struct Child {
    pub copies: Vec<Copy>,
    /// It lies over the page, so nothing else can be clicked while it is there.
    pub covers: bool,
}

fn is_seed(prop: &str) -> bool {
    words(prop).first().is_some_and(|word| SEEDS.contains(&word.as_str()))
}

pub fn is_look(name: &str) -> bool {
    let words = words(name);
    let signs = ["show", "prev", "previous", "optimistic"];
    let sign = words.first().is_some_and(|word| signs.contains(&word.as_str()));
    sign || words.last().is_some_and(|word| LOOKS.contains(&word.as_str()))
}

pub fn callee_name<'b>(call: &'b CallExpression) -> Option<&'b str> {
    match call.callee.get_inner_expression() {
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        _ => None,
    }
}

pub fn hook_call<'b>(declarator: &'b VariableDeclarator<'b>, hook: &str) -> Option<&'b CallExpression<'b>> {
    match declarator.init.as_ref()?.get_inner_expression() {
        Expression::CallExpression(call) if callee_name(call) == Some(hook) => Some(call),
        _ => None,
    }
}

/// `[value, setValue]` of a `useState` call.
pub fn state_pair(declarator: &VariableDeclarator) -> Option<(SymbolId, SymbolId)> {
    hook_call(declarator, "useState")?;
    let BindingPattern::ArrayPattern(pair) = &declarator.id else {
        return None;
    };
    let symbol = |at: usize| {
        pair.elements
            .get(at)?
            .as_ref()?
            .get_binding_identifier()?
            .symbol_id
            .get()
    };
    Some((symbol(0)?, symbol(1)?))
}

pub fn declarators<'b>(statements: &'b [Statement<'b>]) -> impl Iterator<Item = &'b VariableDeclarator<'b>> {
    statements.iter().flat_map(|statement| match statement {
        Statement::VariableDeclaration(variables) => variables.declarations.iter().collect::<Vec<_>>(),
        _ => Vec::new(),
    })
}

fn expression_of<'b>(argument: &'b Argument<'b>) -> Option<&'b Expression<'b>> {
    let written = argument.as_expression()?.get_inner_expression();
    match written {
        Expression::ArrowFunctionExpression(arrow) => arrow.get_expression(),
        _ => Some(written),
    }
}

pub fn read(module: Module, callable: Callable) -> Child {
    let Body::Block(body) = callable.body else {
        return Child::default();
    };
    if !body.span.source_text(module.text).contains("useState") {
        return Child::default();
    }
    let nodes = Nodes::of(module.program);
    let copies = copies(&nodes, callable, &body.statements, body.span).unwrap_or_default();
    Child {
        covers: !copies.is_empty() && cover::covers(module, &nodes, body.span, 0),
        copies,
    }
}

fn copies<'b>(
    nodes: &'b Nodes<'b>,
    callable: Callable<'b, 'b>,
    statements: &'b [Statement<'b>],
    body: Span,
) -> Option<Vec<Copy>> {
    let props = Props::of(nodes, callable, statements)?;
    let uses = Uses {
        nodes,
        props,
        body,
        component: nodes.owner(body)?,
    };
    let mut copies = Vec::new();
    for declarator in declarators(statements) {
        let Some((value, setter)) = state_pair(declarator) else {
            continue;
        };
        let init = hook_call(declarator, "useState")
            .and_then(|call| call.arguments.first())
            .and_then(expression_of);
        let Some(prop) = init.and_then(|init| uses.props.copied(init)) else {
            continue;
        };
        let state = nodes.semantic.scoping().symbol_name(value).to_string();
        let kept = is_seed(&prop) || is_look(&prop) || is_look(&state) || uses.is_kept(setter, &prop);
        if !kept && uses.is_shown(value) && !uses.is_second(value, &prop) {
            copies.push(Copy { prop, state });
        }
    }
    Some(copies)
}

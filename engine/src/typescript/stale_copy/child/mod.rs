//! The props a component keeps the first value of.
mod cover;
pub mod derive;
pub mod forms;
mod handed;
pub mod uses;

use crate::typescript::server_actions::scan::called;
pub use cover::is_cover;

use super::mount::{self, Keys};
use crate::typescript::row_fetches::find::{Body, Callable, Module, function_named};
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use derive::Sources;
use forms::Forms;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, Statement, VariableDeclarator};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use std::rc::Rc;
use uses::Uses;

const MAX_DEPTH: usize = 3;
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

/// What keeps the first value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    State,
    HookForm,
    Formik,
    Mantine,
    Ant,
    AntField,
    Input,
}

#[derive(Clone)]
pub struct Copy {
    pub prop: String,
    /// The name of the state, or what reads the value once.
    pub label: String,
    pub kind: Kind,
    /// The call or element that copies.
    pub at: Span,
    /// The component further down that copies.
    pub through: Option<String>,
    /// The state that holds a copy made by `useState`, and what sets it.
    pub state: Option<(SymbolId, SymbolId)>,
}

/// What a component does with its props, as far as its parents are concerned.
#[derive(Default)]
pub struct Child {
    pub copies: Vec<Copy>,
    /// It lies over the page, so nothing else can be clicked while it is there.
    pub covers: bool,
}

/// The components read so far, by the name the file has for them.
pub type Known = HashMap<String, Rc<Child>>;

pub struct Reading<'m> {
    pub module: Module<'m, 'm>,
    pub known: &'m mut Known,
    pub depth: usize,
}

impl Reading<'_> {
    pub fn child(&mut self, name: &str) -> Rc<Child> {
        let module = self.module;
        let key = format!("{}\0{name}", module.path);
        if let Some(found) = self.known.get(&key) {
            return found.clone();
        }
        let mut child = Child::default();
        if self.depth >= MAX_DEPTH {
            return Rc::new(child);
        }
        {
            self.known.insert(key.clone(), Rc::default());
            function_named(module, name, &mut |found, callable| {
                let mut reading = Reading {
                    module: found,
                    known: &mut *self.known,
                    depth: self.depth + 1,
                };
                child = read(&mut reading, callable);
            });
        }
        let child = Rc::new(child);
        self.known.insert(key, child.clone());
        child
    }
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
    called(&call.callee)
}

pub fn hook_call<'b>(declarator: &'b VariableDeclarator<'b>, hook: &str) -> Option<&'b CallExpression<'b>> {
    match declarator.init.as_ref()?.get_inner_expression() {
        Expression::CallExpression(call) if callee_name(call) == Some(hook) => Some(call),
        _ => None,
    }
}

/// `[value, setValue]` of a `useState` or `useReducer` call.
pub fn state_pair(declarator: &VariableDeclarator) -> Option<(SymbolId, SymbolId)> {
    hook_call(declarator, "useState").or_else(|| hook_call(declarator, "useReducer"))?;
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

/// The states that start with what a prop says.
pub fn states<'b>(uses: &Uses<'_, 'b>, statements: &'b [Statement<'b>]) -> Vec<Copy> {
    let mut copies = Vec::new();
    for declarator in declarators(statements) {
        let Some((value, setter)) = state_pair(declarator) else {
            continue;
        };
        let plain = hook_call(declarator, "useState");
        let reducer = plain.is_none();
        let Some(call) = plain.or_else(|| hook_call(declarator, "useReducer")) else {
            continue;
        };
        let Some(start) = call
            .arguments
            .get(usize::from(reducer))
            .and_then(Argument::as_expression)
        else {
            continue;
        };
        let lazy = matches!(
            start.get_inner_expression(),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
        );
        let derived = if lazy {
            uses.props.returned(start, 0)
        } else {
            uses.props.of_expression(start)
        };
        let Some(derived) = derived else {
            continue;
        };
        let prop = derived.prop;
        let state = uses.nodes.semantic.scoping().symbol_name(value).to_string();
        let plain = is_seed(&prop) && !derived.record && !uses.props.is_read_as_record(value);
        let kept = plain || is_look(&prop) || is_look(&state) || uses.is_kept(setter, &prop);
        if !kept && uses.is_shown(value) && !uses.is_second(value, &prop) {
            copies.push(Copy {
                prop,
                label: state,
                kind: Kind::State,
                at: call.span,
                through: None,
                state: Some((value, setter)),
            });
        }
    }
    copies
}

/// The element stays when another value comes.
fn lasts(module: Module, nodes: &Nodes, copy: &Copy, component: NodeId) -> bool {
    let found = nodes
        .within(copy.at)
        .find(|(_, kind)| matches!(kind, oxc_ast::AstKind::JSXOpeningElement(_)) && kind.span() == copy.at);
    let Some((id, oxc_ast::AstKind::JSXOpeningElement(element))) = found else {
        return true;
    };
    forms::attribute(element, "key").is_none()
        && mount::survives(module, nodes, id, component, &Keys::default()).is_some()
}

pub fn read(reading: &mut Reading, callable: Callable) -> Child {
    let (statements, body): (&[Statement], Span) = match callable.body {
        Body::Block(body) => (&body.statements, body.span),
        Body::Expression(expression) => (&[], expression.span()),
    };
    let module = reading.module;
    let nodes = Nodes::of(module.program);
    let Some(sources) = Sources::of(&nodes, callable, statements) else {
        return Child::default();
    };
    let Some(component) = nodes
        .owner(body)
        .or_else(|| nodes.within(body).next().and_then(|(id, _)| nodes.function(id)))
    else {
        return Child::default();
    };
    let uses = Uses {
        nodes: &nodes,
        props: sources,
        body,
        component,
    };
    let mut copies = states(&uses, statements);
    copies.extend(handed::hooks(reading, (&nodes, body), &uses.props, statements));
    let forms = Forms {
        module,
        nodes: &nodes,
        sources: &uses.props,
        body,
    };
    let drawn = forms.copies(statements).into_iter();
    copies.extend(drawn.filter(|copy| lasts(module, &nodes, copy, component)));
    copies.extend(handed::copies(
        reading,
        &nodes,
        &uses.props,
        component,
        body,
        statements,
    ));
    Child {
        covers: !copies.is_empty() && cover::covers(module, &nodes, body, 0),
        copies,
    }
}

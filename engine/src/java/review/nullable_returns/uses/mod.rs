//! What the callers of a method do with its result.
mod forms;
mod guards;

use super::calls::{Resolved, Scope, Target};
use super::{Model, Project};
use crate::java::review::source::{At, Frame, Source, Span};
pub use forms::Form;
use forms::{form_at, is_boxed};
use guards::{before_cast, is_argument, is_checked_before, is_checked_in_place, is_guard};

pub struct Use<'a> {
    pub line: u32,
    pub form: Form,
    /// The variable that holds the result, if one does.
    pub variable: Option<&'a str>,
}

pub enum Outcome<'a> {
    Use(Use<'a>),
    Checked,
    Neutral,
}

pub struct SiteResult<'p> {
    pub target: Target<'p>,
    pub outcome: Outcome<'p>,
}

/// The local that a result is assigned to.
struct Assigned<'a> {
    name: &'a str,
    kind: &'a str,
    /// The block of the assignment.
    open: At,
    cast: Option<&'a str>,
}

fn is_primitive(kind: &str) -> bool {
    matches!(
        kind,
        "int" | "long" | "short" | "byte" | "char" | "boolean" | "double" | "float"
    )
}

/// The first thing that happens to the variable `name` of type `kind` in a span.
fn first_outcome<'a>(
    source: &Source<'a>,
    span: Span,
    (name, kind): (&'a str, &str),
    passed: impl Fn(At) -> Option<Form>,
) -> Outcome<'a> {
    for at in span.from..span.to {
        if source.text(at) != name || source.text(at - 1) == "." {
            continue;
        }
        if is_guard(source, at) {
            return Outcome::Checked;
        }
        if source.text(at + 1) == "=" {
            return Outcome::Neutral;
        }
        if let Some(form) = form_at(source, at, kind).or_else(|| passed(at)) {
            return Outcome::Use(Use {
                line: source.line(at),
                form,
                variable: Some(name),
            });
        }
    }
    Outcome::Neutral
}

/// The use of an argument by the method that it is passed to.
fn passed_form(scope: &Scope, at: At) -> Option<Form> {
    let source = scope.source();
    let open = source.opener(at);
    if !is_argument(source, at) || source.text(open) != "(" {
        return None;
    }
    let call = scope.resolve(open - 1)?;
    let class = scope.project.class(call.class);
    let name = source.text(open - 1);
    let position = source
        .split(Span::new(open + 1, call.close))
        .into_iter()
        .position(|span| span.has(at))?;
    let mut methods = class
        .methods
        .iter()
        .filter(|method| method.name == name && method.params.len() == call.count && !method.varargs);
    let method = methods.next().filter(|_| methods.next().is_none())?;
    let inside = &scope.project.models[call.class.0].main.source;
    let outcome = first_outcome(inside, method.body, (method.params[position], ""), |_| None);
    matches!(outcome, Outcome::Use(_)).then(|| Form::PassedTo(format!("{}.{name}", class.name)))
}

fn assigned<'a>(scope: &Scope<'_, 'a>, call: &Resolved) -> Option<Assigned<'a>> {
    let source = scope.source();
    let (equals, cast) = before_cast(source, call.start)?;
    let open = source.opener(equals - 1);
    let whole = source.text(equals) == "=" && source.text(call.close + 1) == ";";
    if !whole || !source.is_name(equals - 1) || source.text(open) != "{" {
        return None;
    }
    let name = source.text(equals - 1);
    let inferred = || (source.text(equals - 2) == "var").then_some("var");
    let kind = scope.local_type(name, equals).or_else(inferred)?;
    Some(Assigned { name, kind, open, cast })
}

fn local_outcome<'p>(scope: &Scope<'p, '_>, call: &Resolved, target: &Target, local: &Assigned<'p>) -> Outcome<'p> {
    let source = scope.source();
    let returns = &scope.project.class(target.class).methods[target.method].returns;
    let boxed = is_boxed(returns) || local.cast.is_some_and(is_boxed);
    if boxed && is_primitive(local.kind) {
        return Outcome::Use(Use {
            line: source.line(call.name),
            form: Form::Plain("unboxed"),
            variable: Some(local.name),
        });
    }
    let later = Span::new(call.close + 2, source.partner(local.open));
    first_outcome(source, later, (local.name, local.kind), |at| passed_form(scope, at))
}

fn outcome<'p>(scope: &Scope<'p, '_>, call: &Resolved, target: &Target) -> Outcome<'p> {
    let source = scope.source();
    if is_checked_in_place(source, call.start, call.close)
        || is_checked_before(source, scope.body, call.start, call.close)
    {
        return Outcome::Checked;
    }
    if let Some(local) = assigned(scope, call) {
        return local_outcome(scope, call, target, &local);
    }
    if source.text(call.close + 1) == "." && source.is_name(call.close + 2) {
        return Outcome::Use(Use {
            line: source.line(call.name),
            form: Form::Plain("dereferenced"),
            variable: None,
        });
    }
    Outcome::Neutral
}

fn is_declared(model: &Model, frame: &Frame) -> bool {
    let open = model.main.source.opener(frame.open - 1);
    model.classes.iter().any(|class| class.open == open)
}

/// The calls in the methods of a file. A call in a method of a local class belongs to that method.
pub fn sites_in<'p>(project: &'p Project<'_>, file: usize) -> Vec<SiteResult<'p>> {
    let model = &project.models[file];
    let source = &model.main.source;
    let scopes: Vec<Scope> = source
        .frames
        .iter()
        .filter(|frame| is_declared(model, frame))
        .map(|frame| Scope::new(project, file, frame.open, frame.body))
        .collect();
    let mut owners: Vec<Option<usize>> = vec![None; source.tokens.len()];
    let mut order = Vec::new();
    for (place, scope) in scopes.iter().enumerate() {
        for index in scope.body.from..scope.body.to {
            let owner = usize::try_from(index).ok().and_then(|index| owners.get_mut(index));
            let Some(owner) = owner else { continue };
            if owner.replace(place).is_none() {
                order.push(index);
            }
        }
    }
    let sites = order.into_iter().filter_map(|index| {
        let scope = &scopes[owners[usize::try_from(index).ok()?]?];
        let call = scope.resolve(index)?;
        let target = scope.target(&call)?;
        let outcome = outcome(scope, &call, &target);
        Some(SiteResult { target, outcome })
    });
    sites.collect()
}

pub mod clients;
pub mod dynamic;
pub mod usage;

use super::super::apps::names::Source;
use super::super::apps::{App, Bundler};
use super::guards::fallbacks::has_browser_choice;
use super::module::{Env, Module, member};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, BindingProperty, Expression, PropertyKey};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// A name the bundler leaves out.
    Private,
    /// A public name, taken out of the environment object instead of read from it literally.
    Unspelled,
    /// A name handed to a function that looks it up.
    Computed,
    /// The start of a public name that is put together where it is read.
    Template,
    /// The whole environment object handed on, to code that wants this variable from it.
    Handed,
    /// Without it the module throws as soon as the browser loads it.
    Throws,
}

pub struct Read {
    pub name: String,
    pub kind: Kind,
    pub source: Source,
    pub span: Span,
}

pub fn key_text(key: &PropertyKey) -> Option<String> {
    key.static_name().and_then(|name| name.as_str().map(String::from))
}

pub fn is_written(module: &Module, id: NodeId) -> bool {
    let span = module.span(id);
    match module.above(id).1 {
        AstKind::AssignmentExpression(write) => write.left.span().start == span.start,
        AstKind::UnaryExpression(unary) => unary.operator == oxc_syntax::operator::UnaryOperator::Delete,
        _ => false,
    }
}

/// What reading `name` from the environment gives the browser, when that is nothing.
pub fn missing(app: &App, env: Env, name: &str) -> Option<Kind> {
    if app.is_left_out(name, env.source) {
        return Some(Kind::Private);
    }
    (env.is_emptied && app.bundler == Bundler::Next && app.is_public(name)).then_some(Kind::Unspelled)
}

/// `process.env.X` and `process.env['X']`.
pub fn member_read(module: &Module, app: &App, id: NodeId) -> Option<Read> {
    let (object, name, span) = match module.semantic.nodes().kind(id) {
        AstKind::StaticMemberExpression(member) => {
            (&member.object, Some(member.property.name.to_string()), member.span)
        }
        AstKind::ComputedMemberExpression(member) => {
            (&member.object, super::module::literal(&member.expression), member.span)
        }
        _ => return None,
    };
    let name = name?;
    let env = module.env(object)?;
    let kind = missing(app, env, &name).filter(|_| !is_written(module, id) && !module.fills(app, &name))?;
    (!has_browser_choice(module, id)).then_some(Read {
        name,
        kind,
        source: env.source,
        span,
    })
}

/// `` process.env[`NEXT_PUBLIC_${name}`] ``.
pub fn template_read(module: &Module, app: &App, id: NodeId) -> Option<Read> {
    let AstKind::ComputedMemberExpression(computed) = module.semantic.nodes().kind(id) else {
        return None;
    };
    let Expression::TemplateLiteral(template) = computed.expression.get_inner_expression() else {
        return None;
    };
    let name = template.quasis.first()?.value.raw.as_str().to_string();
    let wanted = app.bundler == Bundler::Next && !template.expressions.is_empty() && name.starts_with(app.prefix());
    let env = module.env(&computed.object).filter(|_| wanted)?;
    Some(Read {
        name,
        kind: Kind::Template,
        source: env.source,
        span: computed.span,
    })
}

pub fn property_read(module: &Module, app: &App, env: Env, property: &BindingProperty) -> Option<Read> {
    let name = key_text(&property.key).filter(|name| !module.fills(app, name))?;
    let kind = match app.bundler == Bundler::Next && app.is_public(&name) {
        true => Kind::Unspelled,
        false => missing(app, env, &name)?,
    };
    Some(Read {
        name,
        kind,
        source: env.source,
        span: property.span,
    })
}

/// `const { X } = process.env`.
pub fn pattern_reads(module: &Module, app: &App, id: NodeId) -> Vec<Read> {
    let AstKind::VariableDeclarator(declarator) = module.semantic.nodes().kind(id) else {
        return Vec::new();
    };
    let BindingPattern::ObjectPattern(pattern) = &declarator.id else {
        return Vec::new();
    };
    let Some(env) = declarator.init.as_ref().and_then(|init| module.env(init)) else {
        return Vec::new();
    };
    pattern
        .properties
        .iter()
        .filter_map(|property| property_read(module, app, env, property))
        .collect()
}

/// The expression is `name.parse`, and the object that validates.
pub fn parser<'x, 'b>(callee: &'x Expression<'b>) -> Option<&'x Expression<'b>> {
    let (object, name) = member(callee)?;
    matches!(name.as_str(), "parse" | "parseAsync" | "safeParse" | "safeParseAsync").then_some(object)
}

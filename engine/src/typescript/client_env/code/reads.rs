//! The reads of the environment at one node that the bundler leaves undefined.
use super::super::apps::{App, Bundler};
use super::super::names::{PUBLIC, is_left_out, is_public};
use super::fallbacks::has_browser_choice;
use super::module::{Module, literal};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, BindingProperty, Expression, ObjectPattern, PropertyKey};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// A name without the public prefix.
    Private(String),
    /// A public name, taken out of the environment object instead of read from it literally.
    Destructured(String),
    /// A public name handed to a function that looks it up.
    Computed(String),
    /// The start of a public name that is put together where it is read.
    Template(String),
    /// The whole environment object handed on, in a module that wants this public variable from it.
    Whole(String),
}

pub fn key_text(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.to_string()),
        PropertyKey::StringLiteral(name) => name.value.as_str().map(String::from),
        _ => None,
    }
}

pub fn is_written(module: &Module, id: NodeId) -> bool {
    let span = module.semantic.nodes().kind(id).span();
    match module.above(id).1 {
        AstKind::AssignmentExpression(write) => write.left.span().start == span.start,
        AstKind::UnaryExpression(unary) => unary.operator == oxc_syntax::operator::UnaryOperator::Delete,
        _ => false,
    }
}

/// `process.env.X` and `process.env['X']`.
pub fn member_read(module: &Module, app: &App, id: NodeId) -> Option<(Kind, Span)> {
    let (object, name, span) = match module.semantic.nodes().kind(id) {
        AstKind::StaticMemberExpression(member) => {
            (&member.object, Some(member.property.name.to_string()), member.span)
        }
        AstKind::ComputedMemberExpression(member) => (&member.object, literal(&member.expression), member.span),
        _ => return None,
    };
    let name = name?;
    let readable = is_left_out(app, &name) && module.is_env(object) && !is_written(module, id);
    (readable && !has_browser_choice(module, id)).then_some((Kind::Private(name), span))
}

/// `` process.env[`NEXT_PUBLIC_${name}`] ``.
pub fn template_read(module: &Module, app: &App, id: NodeId) -> Option<(Kind, Span)> {
    let AstKind::ComputedMemberExpression(member) = module.semantic.nodes().kind(id) else { return None };
    let Expression::TemplateLiteral(template) = member.expression.get_inner_expression() else { return None };
    let first = template.quasis.first()?.value.raw.as_str().to_string();
    let wanted = app.bundler == Bundler::Next && !template.expressions.is_empty() && first.starts_with(PUBLIC);
    (wanted && module.is_env(&member.object)).then(|| (Kind::Template(first), member.span))
}

pub fn property_read(app: &App, property: &BindingProperty) -> Option<(Kind, Span)> {
    let name = key_text(&property.key)?;
    let kind = if app.bundler == Bundler::Next && is_public(&name) && !app.is_unreadable {
        Kind::Destructured(name)
    } else if is_left_out(app, &name) {
        Kind::Private(name)
    } else {
        return None;
    };
    Some((kind, property.span))
}

/// `const { X } = process.env`.
pub fn pattern_reads(module: &Module, app: &App, id: NodeId) -> Vec<(Kind, Span)> {
    let AstKind::VariableDeclarator(declarator) = module.semantic.nodes().kind(id) else { return Vec::new() };
    let BindingPattern::ObjectPattern(pattern) = &declarator.id else { return Vec::new() };
    let pattern: &ObjectPattern = pattern;
    if !declarator.init.as_ref().is_some_and(|init| module.is_env(init)) {
        return Vec::new();
    }
    pattern.properties.iter().filter_map(|property| property_read(app, property)).collect()
}

/// The public variables a module names as keys of an object, without reading each of them literally.
fn wanted_from_whole(module: &Module) -> Option<String> {
    let text = module.parsed.text;
    module.semantic.nodes().iter().find_map(|node| {
        let AstKind::ObjectProperty(property) = node.kind() else { return None };
        let name = key_text(&property.key).filter(|name| is_public(name))?;
        let literal_read = [format!("env.{name}"), format!("env['{name}']"), format!("env[\"{name}\"]")];
        (!literal_read.iter().any(|read| text.contains(read))).then_some(name)
    })
}

/// `schema.parse(process.env)`: the browser gets an object without any variable.
pub fn whole_read(module: &Module, app: &App, id: NodeId) -> Option<(Kind, Span)> {
    let AstKind::StaticMemberExpression(member) = module.semantic.nodes().kind(id) else { return None };
    if app.bundler != Bundler::Next || app.is_unreadable || !module.is_env_member(member) {
        return None;
    }
    let handed = match module.above(id).1 {
        AstKind::CallExpression(call) => {
            call.arguments.iter().any(|argument| argument.span().start == member.span.start)
        }
        AstKind::ObjectProperty(property) => {
            key_text(&property.key).is_some_and(|key| matches!(key.as_str(), "runtimeEnv" | "runtimeEnvStrict"))
        }
        _ => false,
    };
    handed.then(|| wanted_from_whole(module)).flatten().map(|name| (Kind::Whole(name), member.span))
}

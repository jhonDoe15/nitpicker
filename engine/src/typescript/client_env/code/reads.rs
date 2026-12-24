//! The reads of the environment at one node that the bundler leaves undefined.
use super::super::apps::{App, Bundler};
use super::super::names::{PUBLIC, is_left_out, is_public};
use super::module::{Module, literal};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, BindingProperty, Expression, ObjectPattern, PropertyKey};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// A name without the public prefix.
    Private(String),
    /// A public name, taken out of the environment object instead of read from it literally.
    Destructured(String),
    /// A public name handed to a function that looks it up.
    Computed(String),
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

/// The other operands and branches around a read: a public variable or a browser value there is what the browser gets.
fn has_browser_choice(module: &Module, id: NodeId) -> bool {
    let nodes = module.semantic.nodes();
    let own = nodes.kind(id).span();
    let mut inner = own;
    for above in nodes.ancestors(id) {
        let whole = match above.kind() {
            AstKind::LogicalExpression(logical) if logical.operator != LogicalOperator::And => logical.span,
            AstKind::ConditionalExpression(choice)
                if !(choice.test.span().start <= own.start && own.end <= choice.test.span().end) =>
            {
                choice.span
            }
            AstKind::LogicalExpression(_)
            | AstKind::ConditionalExpression(_)
            | AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TemplateLiteral(_)
            | AstKind::ChainExpression(_) => {
                inner = above.kind().span();
                continue;
            }
            _ => return false,
        };
        let text = module.parsed.text;
        let rest = [&text[whole.start as usize..inner.start as usize], &text[inner.end as usize..whole.end as usize]];
        if rest.iter().any(|part| ["_PUBLIC_", "VITE_", "window", "location"].iter().any(|sign| part.contains(sign))) {
            return true;
        }
        inner = whole;
    }
    false
}

fn is_empty(expression: &Expression) -> bool {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str().is_some_and(str::is_empty),
        Expression::Identifier(identifier) => identifier.name == "undefined",
        Expression::NullLiteral(_) => true,
        _ => false,
    }
}

/// Another value stands in where the variable is missing, so code that a server also runs works in both places.
pub fn has_stand_in(module: &Module, span: Span) -> bool {
    let held = module.semantic.nodes().iter().find_map(|node| match node.kind() {
        AstKind::VariableDeclarator(declarator) => {
            let same = declarator.init.as_ref().is_some_and(|init| init.get_inner_expression().span() == span);
            declarator.id.get_binding_identifier().filter(|_| same)?.symbol_id.get()
        }
        _ => None,
    });
    let held_used = held.is_some_and(|symbol| {
        let nodes = module.semantic.nodes();
        module
            .semantic
            .scoping()
            .get_resolved_references(symbol)
            .any(|each| stands_in(module, nodes.kind(each.node_id()).span()))
    });
    held_used || stands_in(module, span)
}

fn stands_in(module: &Module, span: Span) -> bool {
    let within = |outer: Span| outer.start <= span.start && span.end <= outer.end;
    module.semantic.nodes().iter().any(|node| match node.kind() {
        AstKind::LogicalExpression(logical) => {
            logical.operator != LogicalOperator::And && within(logical.left.span()) && !is_empty(&logical.right)
        }
        AstKind::ConditionalExpression(choice) => within(choice.span) && !is_empty(&choice.alternate),
        AstKind::AssignmentPattern(with_default) => within(with_default.span) && !is_empty(&with_default.right),
        AstKind::BindingProperty(property) => {
            property.span == span && matches!(&property.value, BindingPattern::AssignmentPattern(with_default) if !is_empty(&with_default.right))
        }
        _ => false,
    })
}

fn is_written(module: &Module, id: NodeId) -> bool {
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
    (wanted && module.is_env(&member.object)).then(|| (Kind::Computed(format!("{first}…")), member.span))
}

pub fn property_read(app: &App, property: &BindingProperty) -> Option<(Kind, Span)> {
    let name = key_text(&property.key)?;
    let kind = if app.bundler == Bundler::Next && is_public(&name) && !app.is_unreadable() {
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
    if app.bundler != Bundler::Next || app.is_unreadable() || !module.is_env_member(member) {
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

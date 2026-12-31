//! The calls of `handleCallExpression` and `handleNewExpression` in `typescript/visitors/calls.ts` that make the file they
//! name an entry, and the glob imports of the bundler plugins, which this port does not follow.
use oxc_ast::ast::{Argument, CallExpression, Expression, NewExpression};
use oxc_span::GetSpan;

/// A module name that a call holds, and where it is written.
pub(in crate::typescript::knip) struct NamedFile {
    pub specifier: String,
    pub at: u32,
}

/// The first argument, when it is a text without substitutions (`isStringLiteral`).
fn first_text(arguments: &[Argument]) -> Option<NamedFile> {
    let first = arguments.first()?;
    let specifier = match first {
        Argument::StringLiteral(literal) => literal.value.as_str()?.to_string(),
        Argument::TemplateLiteral(template) if template.expressions.is_empty() => {
            template.quasis.first()?.value.cooked.as_ref()?.as_str()?.to_string()
        }
        _ => return None,
    };
    Some(NamedFile {
        specifier,
        at: first.span().start,
    })
}

/// `require.resolve('x')`.
pub(in crate::typescript::knip) fn required_file(call: &CallExpression) -> Option<NamedFile> {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    let is_require = matches!(&member.object, Expression::Identifier(object) if object.name == "require");
    first_text(&call.arguments).filter(|_| is_require && member.property.name == "resolve")
}

/// `require.resolve('x')`, `import.meta.resolve('x')` or, in a file that imports `module`, `register('x')` and
/// `module.register('x')`; a relative name of the last two only counts with `import.meta.url` as its base.
pub(in crate::typescript::knip) fn file_of_call(call: &CallExpression, imports_module: bool) -> Option<NamedFile> {
    if let Some(found) = required_file(call) {
        return Some(found);
    }
    let named = first_text(&call.arguments)?;
    let is_register = match &call.callee {
        Expression::StaticMemberExpression(member) if is_meta(&member.object) => {
            return (member.property.name == "resolve").then_some(named);
        }
        Expression::StaticMemberExpression(member) => {
            let of_module = matches!(&member.object, Expression::Identifier(object) if object.name == "module");
            of_module && member.property.name == "register"
        }
        Expression::Identifier(callee) => callee.name == "register",
        _ => false,
    };
    let has_base = !named.specifier.starts_with('.') || call.arguments.get(1).is_some_and(is_meta_url);
    (imports_module && is_register && has_base && !named.specifier.is_empty()).then_some(named)
}

/// `new URL('x', import.meta.url)`, which may name something that is no file.
pub(in crate::typescript::knip) fn file_of_url(new: &NewExpression) -> Option<NamedFile> {
    let is_url = matches!(&new.callee, Expression::Identifier(callee) if callee.name == "URL");
    let has_base = new.arguments.get(1).is_some_and(is_meta_url);
    first_text(&new.arguments).filter(|_| is_url && has_base)
}

/// `import.meta.glob(..)` or `require.context(..)`, which the plugins of the bundlers read.
pub(in crate::typescript::knip) fn is_glob_import(call: &CallExpression) -> bool {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    match member.property.name.as_str() {
        "glob" => is_meta(&member.object),
        "context" => matches!(&member.object, Expression::Identifier(object) if object.name == "require"),
        _ => false,
    }
}

/// A `MetaProperty`.
fn is_meta(expression: &Expression) -> bool {
    matches!(expression, Expression::ImportMeta(_) | Expression::NewTarget(_))
}

fn is_meta_url(argument: &Argument) -> bool {
    matches!(argument, Argument::StaticMemberExpression(member)
        if is_meta(&member.object) && member.property.name == "url")
}

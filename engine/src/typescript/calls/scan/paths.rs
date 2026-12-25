use crate::typescript::calls::sites::Site;
use oxc_ast::ast::{Argument, BinaryOperator, CallExpression, Expression, NewExpression};

/// Stands for the parts of a path only known at run time.
const ANY: &str = "*";
const DEEPEST: usize = 8;

fn given<'e, 'a>(arguments: &'e [Argument<'a>], at: usize) -> Option<&'e Expression<'a>> {
    arguments.get(at)?.as_expression().map(Expression::get_inner_expression)
}

fn is_import_meta(value: &Expression, property: &str) -> bool {
    matches!(value, Expression::StaticMemberExpression(member)
        if matches!(member.object, Expression::ImportMeta(_)) && member.property.name == property)
}

fn is_folder(value: &Expression) -> bool {
    matches!(value, Expression::Identifier(id) if id.name == "__dirname") || is_import_meta(value, "dirname")
}

/// The name a function is called by, with or without the module it comes from.
fn called_name<'e>(call: &'e CallExpression) -> &'e str {
    match &call.callee {
        Expression::Identifier(id) => id.name.as_str(),
        Expression::StaticMemberExpression(member) => member.property.name.as_str(),
        _ => "",
    }
}

fn beside(path: String) -> String {
    if path.starts_with(['.', '/', '*']) {
        path
    } else {
        format!("./{path}")
    }
}

/// The path of `new URL(path, import.meta.url)`.
fn address(site: &Site, value: &NewExpression, depth: usize) -> Option<String> {
    let named = matches!(&value.callee, Expression::Identifier(id) if id.name == "URL");
    let here = given(&value.arguments, 1).is_some_and(|base| is_import_meta(base, "url"));
    let path = given(&value.arguments, 0).filter(|_| named && here)?;
    Some(beside(pattern(site, path, depth + 1)))
}

fn names_this_file(value: &Expression) -> bool {
    match value.get_inner_expression() {
        Expression::Identifier(id) => id.name == "__filename",
        Expression::CallExpression(call) if called_name(call) == "fileURLToPath" => {
            given(&call.arguments, 0).is_some_and(|url| is_import_meta(url, "url"))
        }
        other => is_import_meta(other, "filename"),
    }
}

/// The path a call of `node:path`, `node:url` or `process` gives, from the folder of the file or the project.
fn computed(site: &Site, call: &CallExpression, depth: usize) -> Option<String> {
    let first = given(&call.arguments, 0);
    match called_name(call) {
        "join" | "resolve" if call.arguments.len() > 1 => {
            let part = |part: &Argument| {
                part.as_expression()
                    .map_or(ANY.to_string(), |part| pattern(site, part, depth + 1))
            };
            let whole = call.arguments.iter().map(part).collect::<Vec<_>>().join("/");
            Some(if whole.starts_with(['.', '/', '*']) {
                whole
            } else {
                format!("/{whole}")
            })
        }
        "dirname" => {
            let file = first?;
            let named = site.given(file).unwrap_or(file);
            names_this_file(named).then(|| ".".to_string())
        }
        "cwd" => Some(String::new()),
        "pathToFileURL" | "fileURLToPath" => Some(pattern(site, first?, depth + 1)),
        "toString" => match &call.callee {
            Expression::StaticMemberExpression(member) => Some(pattern(site, &member.object, depth + 1)),
            _ => None,
        },
        _ => None,
    }
}

/// The path an expression builds, with `*` for the parts only known at run time.
fn pattern(site: &Site, value: &Expression, depth: usize) -> String {
    if depth > DEEPEST {
        return ANY.to_string();
    }
    let value = value.get_inner_expression();
    let known = match value {
        folder if is_folder(folder) => Some(".".to_string()),
        Expression::StringLiteral(text) => text.value.as_str().map(str::to_string),
        Expression::TemplateLiteral(text) => {
            let mut whole = String::new();
            for (at, part) in text.quasis.iter().enumerate() {
                whole.push_str(part.value.raw.as_str());
                if let Some(value) = text.expressions.get(at) {
                    whole.push_str(&pattern(site, value, depth + 1));
                }
            }
            Some(whole)
        }
        Expression::BinaryExpression(joined) if joined.operator == BinaryOperator::Addition => {
            Some(pattern(site, &joined.left, depth + 1) + &pattern(site, &joined.right, depth + 1))
        }
        Expression::Identifier(_) => site.given(value).map(|value| pattern(site, value, depth + 1)),
        Expression::NewExpression(value) => address(site, value, depth),
        Expression::StaticMemberExpression(member) if matches!(member.property.name.as_str(), "href" | "pathname") => {
            Some(pattern(site, &member.object, depth + 1))
        }
        Expression::CallExpression(call) => computed(site, call, depth),
        _ => None,
    };
    known.unwrap_or_else(|| ANY.to_string())
}

/// Every path the expression can stand for.
fn paths(site: &Site, value: &Expression, depth: usize) -> Vec<String> {
    let value = value.get_inner_expression();
    match value {
        _ if depth > DEEPEST => Vec::new(),
        Expression::ConditionalExpression(either) => [
            paths(site, &either.consequent, depth + 1),
            paths(site, &either.alternate, depth + 1),
        ]
        .concat(),
        Expression::LogicalExpression(either) => [
            paths(site, &either.left, depth + 1),
            paths(site, &either.right, depth + 1),
        ]
        .concat(),
        Expression::ArrayExpression(list) => {
            let listed = list.elements.iter().filter_map(|element| element.as_expression());
            listed.flat_map(|element| paths(site, element, depth + 1)).collect()
        }
        Expression::Identifier(_) => site
            .given(value)
            .map(|value| paths(site, value, depth + 1))
            .unwrap_or_default(),
        _ => vec![pattern(site, value, depth)],
    }
}

pub(super) fn imported(site: &Site, source: &Expression) -> Vec<String> {
    let mut found = paths(site, source, 0);
    found
        .iter_mut()
        .for_each(|path| path.truncate(path.find('?').unwrap_or(path.len())));
    found
}

/// A glob with every kind of wildcard written as `*`.
fn plain_glob(glob: &str) -> String {
    let mut depth = 0_usize;
    let mut plain = String::new();
    for letter in glob.chars() {
        match letter {
            '{' | '[' | '(' => {
                if letter == '(' && depth == 0 && plain.ends_with(['@', '!', '+', '*']) {
                    plain.pop();
                }
                depth += 1;
                plain.push('*');
            }
            '}' | ']' | ')' => depth = depth.saturating_sub(1),
            '?' if depth == 0 => plain.push('*'),
            other if depth == 0 => plain.push(other),
            _ => {}
        }
    }
    plain
}

/// Whether a call makes a `require` for this file.
fn makes_require(value: &Expression) -> bool {
    matches!(value.get_inner_expression(), Expression::CallExpression(call) if called_name(call) == "createRequire")
}

pub(super) fn called(site: &Site, call: &CallExpression) -> Vec<String> {
    let Some(source) = given(&call.arguments, 0) else {
        return Vec::new();
    };
    match &call.callee {
        Expression::Identifier(id) if id.name == "require" => imported(site, source),
        callee if makes_require(callee) || site.given(callee).is_some_and(makes_require) => imported(site, source),
        Expression::StaticMemberExpression(member) => match (&member.object, member.property.name.as_str()) {
            (Expression::ImportMeta(_), name) if name.starts_with("glob") => {
                let globs = paths(site, source, 0);
                globs
                    .iter()
                    .filter(|glob| !glob.starts_with('!'))
                    .map(|glob| plain_glob(glob))
                    .collect()
            }
            (Expression::Identifier(id), "context") if id.name == "require" => paths(site, source, 0)
                .iter()
                .map(|folder| format!("{}/*", folder.trim_end_matches('/')))
                .collect(),
            (_, "requireActual" | "importActual") => imported(site, source),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

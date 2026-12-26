//! A statement after the imports, or before the first statement.
use crate::typescript::hashbang;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::view::Node;

fn is_directive(statement: Node) -> bool {
    statement.is("ExpressionStatement") && statement.text("directive").is_some()
}

fn is_head(statement: Node) -> bool {
    statement.is("ImportDeclaration") || is_directive(statement)
}

/// A comment starts on the line the statement ends on.
fn has_trailing_comment(context: &Context, statement: Node) -> bool {
    let rest = &context.file.text[statement.end() as usize..];
    let line_end = statement.end() as usize + rest.find('\n').unwrap_or(rest.len());
    context.file.program.comments.iter().any(|comment| {
        let start = comment.span.start as usize;
        start >= statement.end() as usize
            && start < line_end
            && context.file.text[statement.end() as usize..start].trim().is_empty()
    })
}

/// A comment ends on the line of the statement or on the line above it.
fn has_comment_above(context: &Context, statement: Node) -> bool {
    let touches = |end: usize| {
        let between = &context.file.text[end..statement.start() as usize];
        between.matches('\n').count() <= 1
    };
    let line = hashbang(context.file.text).map(|range| range.end);
    let comments = context
        .file
        .program
        .comments
        .iter()
        .map(|comment| comment.span.end as usize);
    line.into_iter()
        .chain(comments)
        .filter(|end| *end <= statement.start() as usize)
        .any(touches)
}

/// `@Injectable() export class Prices {}`: the statement starts at `export`, behind its decorator.
fn is_behind_decorator(statement: Node) -> bool {
    let declared = statement.node("declaration");
    let decorators = declared.map_or_default(|declared| declared.nodes("decorators"));
    decorators.iter().any(|decorator| decorator.start() < statement.start())
}

pub fn at_module_top(context: &Context, program: Node, text: &str) -> Option<Edit> {
    let body = program.nodes("body");
    let Some(last) = body.iter().rposition(|statement| is_head(*statement)) else {
        let first = body.first().copied()?;
        return (!has_comment_above(context, first) && !is_behind_decorator(first))
            .then(|| Edit::insert(first.start(), format!("{text}\n\n")));
    };
    let headed = body[..=last].iter().all(|statement| is_head(*statement));
    (headed && !has_trailing_comment(context, body[last]))
        .then(|| Edit::insert(body[last].end(), format!("\n\n{text}")))
}

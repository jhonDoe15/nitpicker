use crate::typescript::rules::support::view::{Value, View};
use oxc_allocator::Allocator;
use oxc_parser::{ParseOptions, Parser};
use oxc_span::SourceType;

const TABLE: &str = include_str!("estree-fields.txt");

pub fn kinds() -> impl Iterator<Item = &'static str> {
    TABLE.lines().filter_map(|line| line.split(' ').next())
}

pub fn fields(kind: &str) -> Option<impl Iterator<Item = &'static str>> {
    let line = TABLE.lines().find(|line| line.split(' ').next() == Some(kind))?;
    Some(line.split(' ').skip(1))
}

pub fn all_fields() -> impl Iterator<Item = &'static str> {
    TABLE.lines().flat_map(|line| line.split(' ').skip(1))
}

/// Where a snippet is tried, in order: the text around it, and how to find the node it stands for.
#[derive(Clone, Copy)]
enum Place {
    Statement,
    Expression,
    Member,
    Type,
}

const PLACES: &[(Place, &str, &str)] = &[
    (Place::Statement, "", ""),
    (Place::Expression, "(\n", "\n)"),
    (Place::Member, "class P {\n", "\n}"),
    (Place::Type, "type P =\n", "\n;"),
];

/// The ESTree kind of the node a snippet is: the one statement or declaration it is (an expression statement
/// stands for its expression), else an expression, else a class member, else a type.
pub fn pattern(snippet: &str, typed: bool) -> Result<String, String> {
    compile(snippet, typed).map(|(view, root)| view.at(root).kind().to_string())
}

/// The snippet's tree and the index of the node it stands for.
pub fn compile(snippet: &str, typed: bool) -> Result<(View, u32), String> {
    let source = if typed { SourceType::tsx() } else { SourceType::jsx() }.with_module(true);
    if snippet.trim().is_empty() {
        return Err("the pattern is empty".into());
    }
    let mut first = None;
    for (place, before, after) in PLACES {
        match root(snippet, (*place, before, after), source) {
            Ok((view, index)) if view.at(index).is("TSInstantiationExpression") => {
                let typed = root(snippet, (Place::Type, "type P =\n", "\n;"), source);
                return Ok(typed.unwrap_or((view, index)));
            }
            Ok(found) => return Ok(found),
            Err(reason) => {
                first.get_or_insert(reason);
            }
        }
    }
    Err(first.unwrap_or_default())
}

fn root(snippet: &str, (place, before, after): (Place, &str, &str), source: SourceType) -> Result<(View, u32), String> {
    let text = format!("{before}{snippet}{after}");
    let allocator = Allocator::default();
    let options = ParseOptions {
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&allocator, &text, source).with_options(options).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(error.message.to_string());
    }
    let view = View::of(&parsed.program, crate::typescript::strings::Halves::of(&text));
    let body = view.program().nodes("body");
    let [statement] = body.as_slice() else {
        return Err("a pattern is one expression, statement, declaration, class member or type".into());
    };
    let node = match place {
        Place::Statement if statement.is("BlockStatement") || statement.is("LabeledStatement") => {
            return Err("a block".into());
        }
        Place::Statement => match statement.get("expression") {
            Value::Node(index) if statement.is("ExpressionStatement") => view.at(index),
            _ => *statement,
        },
        Place::Expression => statement.node("expression").ok_or("no expression")?,
        Place::Member => {
            let members = statement
                .node("body")
                .map(|body| body.nodes("body"))
                .unwrap_or_default();
            let [member] = members.as_slice() else {
                return Err("not one class member".into());
            };
            *member
        }
        Place::Type => statement.node("typeAnnotation").ok_or("no type")?,
    };
    let lead = snippet.len() - snippet.trim_start().len();
    let (start, end) = (
        before.len() + lead,
        before.len() + snippet.trim_end().trim_end_matches(';').trim_end().len(),
    );
    let whole = matches!(place, Place::Statement) || (node.start() as usize == start && node.end() as usize == end);
    if !whole {
        return Err("the snippet does not stand for one node".into());
    }
    let index = node.index;
    Ok((view, index))
}

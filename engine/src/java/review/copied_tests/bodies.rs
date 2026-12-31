//! The tests of a file, each with its body spelled without the literals.
use super::layout::Layout;
use crate::java::tokens::{Kind, Token};
use std::ops::Range;

pub struct TestBody {
    pub name: String,
    pub line: u32,
    pub parent: Option<usize>,
    pub shape: String,
}

struct Found {
    name: String,
    line: u32,
    body: Range<usize>,
    marks: Range<usize>,
}

pub fn read(tokens: &[Token], kotlin: bool) -> Vec<TestBody> {
    if !kotlin && !tokens.iter().any(|token| token.text == "@") {
        return Vec::new();
    }
    let layout = Layout::read(tokens);
    (0..tokens.len())
        .filter_map(|at| {
            let method = is_test_annotation(&layout, at)
                .then(|| method_of(&layout, at))
                .flatten();
            let test = method.or_else(|| kotlin.then(|| kotest_at(&layout, at)).flatten())?;
            let mut shape = marks_of(&layout, &test.marks);
            shape.push_str(" | ");
            push_shape(&layout, test.body, &mut shape);
            Some(TestBody {
                name: test.name,
                line: test.line,
                parent: layout.block(at),
                shape,
            })
        })
        .collect()
}

fn is_literal(token: &Token) -> bool {
    matches!(token.kind, Kind::String | Kind::Number | Kind::Char) || matches!(token.text, "true" | "false" | "null")
}

/// A minus that belongs to the number after it.
fn is_negation(layout: &Layout, at: usize) -> bool {
    let tokens = layout.tokens;
    let after_value = at > 0 && (tokens[at - 1].kind != Kind::Operator || matches!(tokens[at - 1].text, ")" | "]"));
    tokens[at].text == "-" && tokens.get(at + 1).is_some_and(|next| next.kind == Kind::Number) && !after_value
}

fn push_shape(layout: &Layout, range: Range<usize>, shape: &mut String) {
    let mut separator = "";
    for at in range.start..range.end.min(layout.tokens.len()) {
        if is_negation(layout, at) {
            continue;
        }
        let token = &layout.tokens[at];
        shape.push_str(separator);
        shape.push_str(if is_literal(token) { "<lit>" } else { token.text });
        separator = " ";
    }
}

/// The annotations of a test, its display name left out.
fn marks_of(layout: &Layout, range: &Range<usize>) -> String {
    let starts: Vec<usize> = range.clone().filter(|at| layout.text(*at) == "@").collect();
    let mut shape = String::new();
    let mut separator = "";
    for (index, from) in starts.iter().enumerate() {
        if layout.text(from + 1) == "DisplayName" {
            continue;
        }
        let to = starts.get(index + 1).copied().unwrap_or(range.end);
        shape.push_str(separator);
        push_shape(layout, *from..to, &mut shape);
        separator = " ";
    }
    shape
}

fn is_test_annotation(layout: &Layout, at: usize) -> bool {
    if layout.text(at) != "@" || (at > 0 && layout.is_name(at - 1)) {
        return false;
    }
    let annotation = &layout.tokens[at..layout.annotation_end(at)];
    let name_end = annotation
        .iter()
        .position(|token| token.text == "(")
        .unwrap_or(annotation.len());
    annotation[..name_end].last().is_some_and(|token| token.text == "Test")
        && !annotation
            .iter()
            .any(|token| matches!(token.text, "dataProvider" | "dataProviderClass"))
}

fn is_member_start(text: &str) -> bool {
    matches!(text, "@" | "fun" | "private" | "internal" | "public" | "protected")
}

/// The end of a Kotlin expression body: where its block ends or the next member starts on a line of its own.
fn expression_end(layout: &Layout, from: usize) -> usize {
    let tokens = layout.tokens;
    let level = layout.depth.get(from).copied().unwrap_or(0);
    (from + 1..tokens.len())
        .find(|at| {
            let depth = layout.depth[*at];
            depth < level
                || (depth == level && tokens[*at].line > tokens[at - 1].line && is_member_start(tokens[*at].text))
        })
        .unwrap_or(tokens.len())
}

fn method_of(layout: &Layout, annotation: usize) -> Option<Found> {
    let tokens = layout.tokens;
    let start = layout.after_annotations(annotation);
    let parameters = (start..tokens.len()).find(|at| matches!(tokens[*at].text, "(" | "{" | "}" | ";"))?;
    if tokens[parameters].text != "(" {
        return None;
    }
    let name = tokens.get(parameters.checked_sub(1)?)?;
    let after = layout.close(parameters).unwrap_or(parameters) + 1;
    let open = (after..tokens.len()).find(|at| matches!(tokens[*at].text, "{" | "=" | ";"))?;
    let body = match tokens[open].text {
        ";" => return None,
        "{" => open + 1..layout.close(open).unwrap_or(open + 1),
        _ => open + 1..expression_end(layout, open + 1),
    };
    Some(Found {
        name: name.text.to_string(),
        line: name.line,
        body,
        marks: layout.first_annotation(annotation)..start,
    })
}

fn starts_statement(tokens: &[Token], at: usize) -> bool {
    at == 0 || matches!(tokens[at - 1].text, "{" | "}" | ";") || tokens[at - 1].line < tokens[at].line
}

/// `test("name") {` and its kind, or a name right before the block.
fn kotest_at(layout: &Layout, at: usize) -> Option<Found> {
    let tokens = layout.tokens;
    let is_text = |at: usize| tokens.get(at).is_some_and(|token| token.kind == Kind::String);
    let call = matches!(tokens[at].text, "test" | "it" | "should" | "xtest" | "xit" | "xshould")
        && layout.text(at + 1) == "("
        && is_text(at + 2)
        && layout.text(at + 3) == ")"
        && layout.text(at + 4) == "{";
    let (label, open) = if call {
        (at + 2, at + 4)
    } else if is_text(at) && layout.text(at + 1) == "{" {
        (at, at + 1)
    } else {
        return None;
    };
    starts_statement(tokens, at).then(|| Found {
        name: tokens[label].text.replace('"', ""),
        line: tokens[at].line,
        body: open + 1..layout.close(open).unwrap_or(open + 1),
        marks: 0..0,
    })
}

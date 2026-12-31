//! Whether and how a method can return `null`.
use super::declarations::parameters;
use super::javadoc::Documented;
use super::methods::Method;
use crate::java::review::source::{At, Source, Span};

const STUB_TOKENS: At = 3;
const EXIT_SPAN: At = 8;

#[derive(Clone, Copy)]
pub struct Nullable {
    /// `return`, `local` or `javadoc`.
    pub why: &'static str,
    pub line: u32,
}

fn is_word(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn returns_no_reference(returns: &str) -> bool {
    let base = match returns.split_once('<') {
        Some((base, rest)) if rest.ends_with('>') => base,
        _ => returns,
    };
    matches!(
        base,
        "void" | "boolean" | "byte" | "short" | "int" | "long" | "char" | "float" | "double" | "Boolean"
    ) || base.strip_prefix("Optional").is_some_and(is_word)
}

fn says_null(annotation: &str) -> bool {
    matches!(annotation, "CheckForNull" | "NotNull" | "Nonnull")
        || ["NonNull", "Null"]
            .iter()
            .any(|prefix| annotation.strip_prefix(prefix).is_some_and(is_word))
}

/// Whether the rule judges a method: its type and its annotations leave open that it returns `null`.
pub fn is_eligible(method: &Method) -> bool {
    !method.varargs
        && !returns_no_reference(&method.returns)
        && !method.annotations.iter().any(|annotation| says_null(annotation))
}

fn is_creation(source: &Source, paren: At) -> bool {
    let mut at = paren - 1;
    while source.text(at) != "new" && (source.is_name(at) || matches!(source.text(at), "." | "<" | ">" | "," | "?")) {
        at -= 1;
    }
    source.text(at) == "new" && at < paren - 1
}

/// Whether a token stands in a body itself, not in a lambda or an anonymous class in it.
fn is_directly_in(source: &Source, index: At, body_open: At) -> bool {
    !source.openers(index).take_while(|open| *open != body_open).any(|open| {
        let before = source.text(open - 1);
        source.text(open) == "{" && (before == "->" || (before == ")" && is_creation(source, source.partner(open - 1))))
    })
}

/// The `)` of the condition that the statement at `at` depends on, if it is one.
fn condition_close(source: &Source, at: At) -> At {
    let block = source.opener(at);
    let bare = source.text(at - 1) == ")" && source.text(source.partner(at - 1) - 1) == "if";
    if source.text(block) == "{" && !bare {
        block - 1
    } else {
        at - 1
    }
}

/// Whether a return only answers a parameter that is `null` itself.
fn guards_parameter(source: &Source, method: &Method, at: At) -> bool {
    let close = condition_close(source, at);
    let open = source.partner(close);
    if source.text(close) != ")" || source.text(open - 1) != "if" {
        return false;
    }
    let compares = (open + 1..close - 2).any(|index| {
        source.text(index + 1) == "=="
            && source.text(index + 2) == "null"
            && method.params.contains(&source.text(index))
    });
    compares && !source.has_text(Span::new(open + 1, close), |text| text == "&&")
}

fn follows_exit(source: &Source, at: At) -> bool {
    source.text(at - 1) == ";"
        && source.text(at - 2) == ")"
        && ((at - EXIT_SPAN).max(0) + 1..at).any(|index| source.text(index) == "exit" && source.text(index - 1) == ".")
}

fn null_return(source: &Source, method: &Method) -> Option<u32> {
    if method.body.len() <= STUB_TOKENS {
        return None;
    }
    (method.body.from..method.body.to)
        .find(|index| {
            source.text(*index) == "return"
                && source.text(index + 1) == "null"
                && source.text(index + 2) == ";"
                && is_directly_in(source, *index, method.body.from - 1)
                && !guards_parameter(source, method, *index)
                && !follows_exit(source, *index)
        })
        .map(|index| source.line(index))
}

/// The statement of a body, or the block in it, that holds an assignment.
fn statement_around(source: &Source, assignment: At, body_open: At) -> Span {
    if source.opener(assignment) == body_open {
        let end = source.find(assignment + 1, |text| text == ";").unwrap_or(-1);
        return Span::new(assignment, end);
    }
    let open = source
        .openers(assignment)
        .take_while(|open| *open != body_open)
        .last()
        .unwrap_or(assignment);
    Span::new(open, source.partner(open))
}

/// Whether an assignment stands under an `if` that has no `else`.
fn is_on_some_path(source: &Source, assignment: At, body_open: At) -> bool {
    let Span { from, to } = statement_around(source, assignment, body_open);
    let keyword = source.partner(from - 1) - 1;
    source.text(from - 1) == ")"
        && source.text(keyword) == "if"
        && source.text(keyword - 1) != "else"
        && source.text(to + 1) != "else"
}

fn starts_null(source: &Source, body_open: At, index: At) -> bool {
    source.text(index + 1) == "="
        && source.text(index + 2) == "null"
        && source.text(index + 3) == ";"
        && source.opener(index) == body_open
        && source.is_name(index)
        && (source.is_name(index - 1) || source.text(index - 1) == ">")
}

/// The line that returns a local whose every assignment after `from` is on some path only.
fn local_return(source: &Source, body: Span, name: &str, from: At) -> Option<u32> {
    let body_open = body.from - 1;
    let (mut assigned, mut returned) = (false, None);
    for index in from..body.to {
        if source.text(index) != name || source.text(index - 1) == "." {
            continue;
        }
        match source.text(index + 1) {
            "=" if !is_on_some_path(source, index, body_open) => return None,
            "=" => assigned = true,
            "==" | "!=" if source.text(index + 2) == "null" => return None,
            ";" if source.text(index - 1) == "return" && source.opener(index) == body_open => {
                returned = Some(source.line(index));
            }
            _ => {}
        }
    }
    returned.filter(|_| assigned)
}

fn null_local(source: &Source, body: Span) -> Option<u32> {
    (body.from..body.to)
        .filter(|index| starts_null(source, body.from - 1, *index))
        .find_map(|index| local_return(source, body, source.text(index), index + 4))
}

/// Whether the documentation makes `null` depend on a parameter that is a flag.
fn depends_on_flag(source: &Source, method: &Method, tag: &str) -> bool {
    parameters(source, method.open).into_iter().any(|declared| {
        declared.kind == "boolean"
            && tag
                .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_'))
                .any(|word| word == declared.name)
    })
}

pub fn nullable_of(source: &Source, method: &Method, documented: &Documented) -> Option<Nullable> {
    if !is_eligible(method) {
        return None;
    }
    if let Some(line) = null_return(source, method) {
        return Some(Nullable { why: "return", line });
    }
    if let Some(line) = null_local(source, method.body) {
        return Some(Nullable { why: "local", line });
    }
    let line = source.line(method.open - 1);
    let tag = documented.get(&(method.name, line))?;
    (!depends_on_flag(source, method, tag)).then_some(Nullable { why: "javadoc", line })
}

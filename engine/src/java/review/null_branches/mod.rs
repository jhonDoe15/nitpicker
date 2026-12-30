//! `NullBranchFallThrough`: an `if (x == null)` that does something, goes on, and uses `x` after it all the same.
mod fields;
mod shown;
mod uses;

use super::source::{At, Branch, Source, Span};
use super::{Row, row};
use serde_json::json;

pub fn rows(display: &str, source: &Source) -> Vec<Row> {
    (0..source.len())
        .filter(|index| source.text(*index) == "if")
        .filter_map(|index| fall_through(display, source, index))
        .collect()
}

fn fall_through(display: &str, source: &Source, index: At) -> Option<Row> {
    let open = index + 1;
    let (close, block) = (source.partner(open), source.opener(index));
    if source.text(open) != "(" || close < 0 || source.text(block) != "{" || !starts_statement(source, index) {
        return None;
    }
    let at = null_check(source, Span::new(open + 1, close)).filter(|at| source.is_name(*at))?;
    let name = source.text(at);
    let branch = branch_of(source, close + 1);
    if source.text(branch.next) == "else" || leaves(source, branch.span, name) {
        return None;
    }
    let calls = called_in(source, branch.span);
    let acts =
        !calls.is_empty() || source.has_text(branch.span, |text| is_assignment(text) || matches!(text, "++" | "--"));
    let initialises = calls.iter().any(|call| !is_writer(call));
    if !acts || (initialises && fields::is_field(source, at)) {
        return None;
    }
    // A block that is never closed runs to the end of the file.
    let end = if source.partner(block) < 0 {
        source.len()
    } else {
        source.partner(block)
    };
    let rest = Span::new(branch.next, end);
    let used = uses::first(source, rest, name, &calls)?;
    let method = source.frame_at(index).map_or("", |frame| source.frames[frame].name);
    let shown = shown::text(source, used);
    Some(row(
        display,
        source.line(index),
        json!({ "name": name, "use": shown, "method": method }),
    ))
}

fn starts_statement(source: &Source, index: At) -> bool {
    let previous = source.text(index - 1);
    index == 0
        || matches!(previous, ";" | "{" | "}")
        || (source.kotlin && source.starts_line(index) && previous != "else")
}

/// The variable that a condition compares with null, and with nothing else.
fn null_check(source: &Source, condition: Span) -> Option<At> {
    let from = condition.from;
    let member = source.text(from) == "this" && condition.len() > 1 && source.text(from + 1) == ".";
    let first = if member { from + 2 } else { from };
    if condition.to - first != 3 || source.text(first + 1) != "==" {
        return None;
    }
    if source.text(first + 2) == "null" {
        return Some(first);
    }
    (source.text(first) == "null" && !member).then_some(first + 2)
}

fn branch_of(source: &Source, start: At) -> Branch {
    source.block_branch(start).unwrap_or_else(|| {
        let (index, ends) = source.statement_stop(start);
        let end = if ends && !source.kotlin { index + 1 } else { index };
        Branch {
            span: Span::new(start, end),
            next: end,
        }
    })
}

fn is_assignment(text: &str) -> bool {
    matches!(text, "=" | "+=" | "-=" | "*=" | "/=")
}

fn exits_at(source: &Source, index: At) -> bool {
    let text = source.text(index);
    if source.text(index - 1) == "." {
        return text == "exit" && source.text(index - 2) == "System";
    }
    matches!(
        text,
        "return" | "throw" | "break" | "continue" | "exitProcess" | "error" | "TODO"
    )
}

/// Whether the branch ends the method or loop, or gives the variable a value.
fn leaves(source: &Source, branch: Span, name: &str) -> bool {
    (branch.from..branch.to).any(|index| {
        exits_at(source, index)
            || (source.text(index) == name && is_assignment(source.text(index + 1)) && source.text(index - 1) != ".")
    })
}

fn called_in<'a>(source: &Source<'a>, branch: Span) -> Vec<&'a str> {
    (branch.from..branch.to)
        .filter(|index| source.text(*index) == "(" && source.is_name(index - 1))
        .map(|index| source.text(index - 1))
        .collect()
}

fn is_writer(name: &str) -> bool {
    matches!(
        name,
        "append"
            | "print"
            | "println"
            | "printf"
            | "write"
            | "add"
            | "put"
            | "log"
            | "warn"
            | "info"
            | "error"
            | "debug"
            | "trace"
            | "format"
    )
}

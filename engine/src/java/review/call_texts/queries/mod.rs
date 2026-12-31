//! `MalformedQueryText`: query text that its joined parts make malformed (`query_text.rs`).
mod chains;

use crate::java::review::source::{At, Source};
use crate::java::review::{Row, row};
use crate::java::tokens::Kind;
use crate::query_text::{Problem, is_full_query, query_text_problem, run_together};
use chains::{Operand, chain_from, chain_text, next_statement, string_text};
use serde_json::{Value, json};

const START: usize = 40;

fn is_query_call(name: &str) -> bool {
    matches!(
        name,
        "query"
            | "queryForList"
            | "queryForObject"
            | "queryForMap"
            | "queryForRowSet"
            | "update"
            | "batchUpdate"
            | "execute"
            | "prepareStatement"
            | "prepareCall"
            | "createNativeQuery"
            | "createQuery"
            | "executeQuery"
            | "executeUpdate"
            | "nativeQuery"
            | "format"
            | "sql"
    )
}

/// Whether nothing is added to the text of the tokens from `start` to `end` later.
fn is_complete(source: &Source, (start, end): (At, At), text: &str) -> bool {
    let before = source.text(start - 1);
    if before == "(" && is_query_call(source.text(start - 2)) && matches!(source.text(end), ")" | ",") {
        return true;
    }
    if before == "return" {
        return is_full_query(text);
    }
    if !matches!(before, "=" | "+=") || !source.is_name(start - 2) {
        return false;
    }
    let after = if source.text(end) == ";" { end + 1 } else { end };
    let name = source.text(start - 2);
    next_statement(source, after).is_some_and(|next| !source.has_text(next, |text| text == name))
}

fn adjacent(source: &Source, operands: &[Operand]) -> Option<Problem> {
    let text = |operand: &Operand| {
        let token = source.token(operand.from).filter(|_| operand.literal)?;
        Some(string_text(token, source.kotlin))
    };
    operands
        .windows(2)
        .find_map(|pair| run_together(&text(&pair[0])?, &text(&pair[1])?))
}

fn data(problem: Problem, text: &str) -> Value {
    match problem {
        Problem::Operand { snippet } => json!({ "name": "operand", "key": snippet }),
        Problem::Joined { snippet } => json!({ "name": "joined", "key": snippet }),
        Problem::Count { columns, values } => {
            let units: Vec<u16> = text.encode_utf16().take(START).collect();
            json!({ "name": "count", "key": String::from_utf16_lossy(&units), "columns": columns, "values": values })
        }
    }
}

pub fn rows(display: &str, source: &Source) -> Vec<Row> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < source.len() {
        if !source.is(index, Kind::String) || source.text(index - 1) == "+" {
            index += 1;
            continue;
        }
        let (operands, end) = chain_from(source, index);
        let text = chain_text(source, &operands);
        let complete = is_complete(source, (index, end), &text);
        if let Some(problem) = query_text_problem(&text, complete).or_else(|| adjacent(source, &operands)) {
            found.push(row(display, source.line(index), data(problem, &text)));
        }
        index = end;
    }
    found
}

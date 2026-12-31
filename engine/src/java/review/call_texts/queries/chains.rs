//! Texts joined with `+`, as the program sees them.
use crate::java::review::source::{At, Source, Span};
use crate::java::tokens::{Token, template};
use crate::query_text::OPAQUE;
use regex::{Captures, Regex};
use std::sync::OnceLock;

pub struct Operand {
    pub from: At,
    pub literal: bool,
}

/// Escapes, those together with Kotlin's templates, and what a text block holds.
fn patterns() -> &'static [Regex; 3] {
    static PATTERNS: OnceLock<[Regex; 3]> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let escape = r"\\(u+[0-9A-Fa-f]{4}|[0-3]?[0-7]{1,2}|\r\n|(?s:[^0-7]))";
        [
            escape.to_string(),
            format!("{escape}|{}", template().as_str()),
            r#"^"""\r?\n?((?s:.*))"""$"#.to_string(),
        ]
        .map(|pattern| Regex::new(&pattern).expect("pattern"))
    })
}

fn unescaped(escape: &str) -> String {
    let code = match escape.strip_prefix('u') {
        Some(digits) => u32::from_str_radix(digits.trim_start_matches('u'), 16).ok(),
        None => u32::from_str_radix(escape, 8).ok(),
    };
    if let Some(code) = code {
        return char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER).to_string();
    }
    match escape {
        "b" => "\u{8}",
        "t" => "\t",
        "n" => "\n",
        "f" => "\u{C}",
        "r" => "\r",
        "s" => " ",
        "\n" | "\r" | "\r\n" => "",
        other => other,
    }
    .to_string()
}

fn replaced(found: &Captures) -> String {
    found
        .get(1)
        .map_or_else(|| OPAQUE.to_string(), |escape| unescaped(escape.as_str()))
}

pub fn string_text(token: Token, kotlin: bool) -> String {
    let [escape, part, block] = patterns();
    let block = block
        .captures(token.text)
        .and_then(|found| found.get(1))
        .map(|text| text.as_str());
    if let Some(block) = block.filter(|_| kotlin) {
        return template().replace_all(block, OPAQUE).into_owned();
    }
    let text = block.unwrap_or_else(|| {
        let mut letters = token.text.chars();
        letters.next();
        letters.next_back();
        letters.as_str()
    });
    let pattern = if kotlin { part } else { escape };
    pattern.replace_all(text, replaced).into_owned()
}

fn ends_operand(source: &Source, from: At, index: At) -> bool {
    matches!(
        source.text(index),
        "+" | ";" | "," | ")" | "]" | "}" | "?" | ":" | "&&" | "||" | "==" | "!=" | "{" | "->" | "=" | "+="
    ) || (source.kotlin && index > from && source.starts_line(index))
}

fn operand_end(source: &Source, from: At) -> At {
    let mut end = from;
    for step in source.forward(from) {
        if !step.group && ends_operand(source, from, step.index) {
            break;
        }
        end = step.end;
    }
    end
}

/// The operands from the string at `start` on, and where they end.
pub fn chain_from(source: &Source, start: At) -> (Vec<Operand>, At) {
    let mut operands = vec![Operand {
        from: start,
        literal: true,
    }];
    let mut end = start + 1;
    while source.text(end) == "+" && end + 1 < source.len() {
        let from = end + 1;
        let literal = source.is(from, crate::java::tokens::Kind::String);
        end = if literal {
            from + 1
        } else {
            operand_end(source, from).max(from + 1)
        };
        operands.push(Operand { from, literal });
    }
    (operands, end)
}

pub fn chain_text(source: &Source, operands: &[Operand]) -> String {
    let text = |operand: &Operand| {
        let token = source.token(operand.from).filter(|_| operand.literal);
        token.map_or_else(|| OPAQUE.to_string(), |token| string_text(token, source.kotlin))
    };
    operands.iter().map(text).collect()
}

/// The statement that starts at `from`, unless its block ends there.
pub fn next_statement(source: &Source, from: At) -> Option<Span> {
    for step in source.forward(from) {
        let text = source.text(step.index);
        if text == "}" && !step.group {
            return None;
        }
        let block = text == "{"
            && step.group
            && matches!(
                source.text(from),
                "if" | "for" | "while" | "try" | "synchronized" | "switch" | "when"
            );
        if block || (!source.kotlin && text == ";" && !step.group) {
            return Some(Span::new(from, step.end));
        }
        if source.kotlin && step.index > from && source.starts_line(step.index) {
            return Some(Span::new(from, step.index));
        }
    }
    None
}

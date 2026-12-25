//! Literal (`|`) and folded (`>`) block scalars, with clip or strip chomping and no indentation indicator.
use super::{Reader, ends_value};
use serde_json::Value;

impl Reader<'_> {
    /// A `|` or `>` scalar whose header is `header`, on the current line, for a node of the `parent` indent.
    pub(super) fn block_scalar(&mut self, parent: usize, header: &str) -> Option<Value> {
        let literal = header.starts_with('|');
        let rest = &header[1..];
        let (strip, rest) = match rest.strip_prefix('-') {
            Some(after) => (true, after),
            None => (false, rest),
        };
        if !rest.is_empty() && !(rest.starts_with(' ') && ends_value(rest.trim_start_matches(' '))) {
            return None;
        }
        self.at += 1;
        let content = self.lines[self.at..]
            .iter()
            .find(|line| !line.text.is_empty())
            .map_or(0, |line| line.indent);
        let leading = self.lines[self.at..].iter().take_while(|line| line.text.is_empty());
        if leading.clone().any(|line| line.indent > content.max(parent)) {
            return None;
        }
        if content <= parent {
            return Some(Value::from(""));
        }
        let mut lines: Vec<Option<String>> = Vec::new();
        while let Some(line) = self.current() {
            if line.text.is_empty() && line.indent <= content {
                lines.push(None);
            } else if line.indent >= content {
                lines.push(Some(format!("{}{}", " ".repeat(line.indent - content), line.text)));
            } else {
                break;
            }
            self.at += 1;
        }
        while lines.last().is_some_and(Option::is_none) {
            lines.pop();
        }
        if lines
            .last()
            .is_some_and(|line| line.as_deref().is_some_and(|text| text.trim().is_empty()))
        {
            return None;
        }
        let text = if literal {
            literal_text(&lines)
        } else {
            folded_text(&lines)?
        };
        Some(Value::from(if strip || lines.is_empty() { text } else { text + "\n" }))
    }
}

fn literal_text(lines: &[Option<String>]) -> String {
    lines
        .iter()
        .map(|line| line.as_deref().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Line breaks between two lines that do not start with a space fold to a space (or, after empty lines, to one
/// newline per empty line); around a more indented line they are kept.
fn folded_text(lines: &[Option<String>]) -> Option<String> {
    let mut text = String::new();
    let mut blanks = 0;
    let mut previous: Option<bool> = None;
    for line in lines {
        let Some(line) = line else {
            blanks += 1;
            continue;
        };
        if line.trim().is_empty() || line.ends_with(' ') {
            return None;
        }
        let normal = !line.starts_with(' ');
        text += &match previous {
            None => "\n".repeat(blanks),
            Some(true) if normal => {
                if blanks == 0 {
                    " ".to_string()
                } else {
                    "\n".repeat(blanks)
                }
            }
            Some(_) => "\n".repeat(blanks + 1),
        };
        text += line;
        previous = Some(normal);
        blanks = 0;
    }
    Some(text)
}

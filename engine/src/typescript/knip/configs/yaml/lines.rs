//! Plain scalars and flow collections that go on over the next lines.
use super::Reader;
use super::scalar::{flow, inline_end, plain_body, resolve};
use serde_json::Value;

impl Reader<'_> {
    /// A plain scalar starting with `text`: lines indented deeper than `parent` fold into it, one space per line
    /// break and one newline per empty line, until a comment.
    pub(super) fn plain_lines(&mut self, parent: isize, text: &str) -> Option<Value> {
        let (first, mut ended) = plain_body(text, false)?;
        let mut folded = first.to_string();
        self.at += 1;
        let mut blanks = 0;
        while !ended {
            let Some(line) = self.current() else { break };
            if line.text.is_empty() {
                blanks += 1;
                self.at += 1;
                continue;
            }
            if (line.indent as isize) <= parent || line.text.starts_with('#') {
                break;
            }
            let (body, comment) = plain_body(line.text, true)?;
            folded += &if blanks == 0 {
                " ".to_string()
            } else {
                "\n".repeat(blanks)
            };
            folded += body;
            blanks = 0;
            ended = comment;
            self.at += 1;
        }
        resolve(&folded)
    }

    /// A flow collection starting with `text`, closed on this line or on a later one indented deeper than `parent`.
    pub(super) fn flow_lines(&mut self, parent: isize, text: &str) -> Option<Value> {
        let mut joined = text.to_string();
        let mut depth = 0;
        loop {
            let line = joined.rsplit('\n').next().unwrap_or_default();
            depth = flow_depth(line, depth)?;
            self.at += 1;
            if depth == 0 {
                break;
            }
            let next = self.current()?;
            if !next.text.is_empty() && (next.indent as isize) <= parent {
                return None;
            }
            joined.push('\n');
            joined += next.text;
        }
        let (value, rest) = flow(&joined)?;
        inline_end(rest).then_some(value)
    }
}

/// The bracket depth after `line`, starting from `depth` (0 once the collection closes); `None` for a quote left
/// open or a comment inside the collection.
fn flow_depth(line: &str, mut depth: usize) -> Option<usize> {
    let mut chars = line.char_indices().peekable();
    while let Some((_, c)) = chars.next() {
        match c {
            '[' | '{' => depth += 1,
            ']' | '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(0);
                }
            }
            '#' => return None,
            '"' => loop {
                match chars.next()?.1 {
                    '\\' => {
                        chars.next()?;
                    }
                    '"' => break,
                    _ => {}
                }
            },
            '\'' => loop {
                if chars.next()?.1 == '\'' {
                    if chars.peek().is_some_and(|&(_, next)| next == '\'') {
                        chars.next();
                    } else {
                        break;
                    }
                }
            },
            _ => {}
        }
    }
    Some(depth)
}

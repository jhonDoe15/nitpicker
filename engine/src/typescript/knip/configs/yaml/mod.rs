//! knip reads `.yml` and `.yaml` files, and `…rc` files first, with `parse` of the `yaml` package (YAML 1.2, core
//! schema, every error thrown). This reads a strict subset of it: block mappings and sequences, one-line scalars and
//! flow collections, literal and simple folded block scalars. Everything else (tabs, anchors, aliases, tags, complex
//! keys, multi-line plain or quoted scalars, several documents, duplicate keys, keys that are no text) answers `None`,
//! also where the package would throw.
mod block;
mod lines;
mod scalar;

#[cfg(test)]
mod tests;

use scalar::{Entry, entry, inline, js_object};
use serde_json::Value;

pub use scalar::js_order;

#[derive(Clone, Copy)]
struct Line<'a> {
    indent: usize,
    text: &'a str,
}

struct Reader<'a> {
    lines: Vec<Line<'a>>,
    at: usize,
}

pub fn parse(source: &str) -> Option<Value> {
    if !source.chars().all(allowed) || source.split('\r').skip(1).any(|rest| !rest.starts_with('\n')) {
        return None;
    }
    let source = source.replace("\r\n", "\n");
    let lines: Vec<Line> = source
        .split('\n')
        .map(|raw| {
            let indent = raw.len() - raw.trim_start_matches(' ').len();
            Line {
                indent,
                text: &raw[indent..],
            }
        })
        .collect();
    let mut reader = Reader { lines, at: 0 };
    reader.skip_blank();
    if reader
        .current()
        .is_some_and(|line| line.indent == 0 && is_marker(line.text, "---"))
    {
        let rest = &reader.lines[reader.at].text[3..];
        if !rest.trim_start_matches(' ').is_empty() && !(rest.starts_with(' ') && rest.trim_start().starts_with('#')) {
            return None;
        }
        reader.at += 1;
    }
    let first = reader.at;
    if reader.lines[first..]
        .iter()
        .any(|line| line.indent == 0 && marker_or_directive(line.text))
    {
        return None;
    }
    reader.skip_blank();
    let value = if reader.current().is_none() {
        Value::Null
    } else {
        reader.node(-1)?
    };
    reader.skip_blank();
    if reader.current().is_some() { None } else { Some(value) }
}

fn allowed(c: char) -> bool {
    matches!(c, '\n' | '\r' | ' '..='~')
        || (c >= '\u{a0}' && !matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'))
}

fn is_marker(text: &str, marker: &str) -> bool {
    text.strip_prefix(marker)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

fn marker_or_directive(text: &str) -> bool {
    is_marker(text, "---") || is_marker(text, "...") || text.starts_with('%')
}

fn is_sequence_line(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

fn is_blank(line: &Line) -> bool {
    line.text.is_empty() || line.text.starts_with('#')
}

fn ends_value(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with('#')
}

impl<'a> Reader<'a> {
    fn current(&self) -> Option<Line<'a>> {
        self.lines.get(self.at).copied()
    }

    fn skip_blank(&mut self) {
        while self.current().is_some_and(|line| is_blank(&line)) {
            self.at += 1;
        }
    }

    fn next_indent(&mut self) -> Option<usize> {
        self.skip_blank();
        self.current().map(|line| line.indent)
    }

    /// The node starting at the current line, which is not blank and indented deeper than `parent`.
    fn node(&mut self, parent: isize) -> Option<Value> {
        let line = self.current()?;
        if is_sequence_line(line.text) {
            return self.sequence(line.indent);
        }
        if let Entry::Pair(..) = entry(line.text)? {
            return self.mapping(line.indent);
        }
        let value = self.value(parent, line.text)?;
        self.closed(parent).then_some(value)
    }

    /// The node that starts with `text` on the current line (after a key, a `- ` or its indent) and the lines it goes
    /// on to, which are indented deeper than `parent`.
    fn value(&mut self, parent: isize, text: &str) -> Option<Value> {
        match text.chars().next()? {
            '|' | '>' if parent >= 0 => self.block_scalar(parent as usize, text),
            '|' | '>' => None,
            '[' | '{' => self.flow_lines(parent, text),
            '"' | '\'' => {
                let value = inline(text)?;
                self.at += 1;
                Some(value)
            }
            _ => self.plain_lines(parent, text),
        }
    }

    fn closed(&mut self, parent: isize) -> bool {
        self.next_indent().is_none_or(|indent| (indent as isize) <= parent)
    }

    fn sequence(&mut self, indent: usize) -> Option<Value> {
        let mut items = Vec::new();
        while let Some(found) = self.next_indent() {
            let line = self.lines[self.at];
            if found < indent {
                break;
            }
            if found > indent {
                return None;
            }
            if !is_sequence_line(line.text) {
                break;
            }
            let rest = line.text[1..].trim_start_matches(' ');
            let value = if ends_value(rest) {
                self.at += 1;
                self.nested(indent)?
            } else {
                self.lines[self.at] = Line {
                    indent: indent + line.text.len() - rest.len(),
                    text: rest,
                };
                self.node(indent as isize)?
            };
            if !self.closed(indent as isize) {
                return None;
            }
            items.push(value);
        }
        Some(Value::Array(items))
    }

    fn nested(&mut self, indent: usize) -> Option<Value> {
        match self.next_indent() {
            Some(found) if found > indent => self.node(indent as isize),
            _ => Some(Value::Null),
        }
    }

    fn mapping(&mut self, indent: usize) -> Option<Value> {
        let mut entries: Vec<(String, Value)> = Vec::new();
        while let Some(found) = self.next_indent() {
            if found < indent {
                break;
            }
            let line = self.lines[self.at];
            let Entry::Pair(key, rest) = entry(line.text)? else {
                return None;
            };
            if found > indent || entries.iter().any(|(seen, _)| *seen == key) || key == "<<" || key == "__proto__" {
                return None;
            }
            let rest = rest.trim_start_matches(' ');
            let value = if ends_value(rest) {
                self.at += 1;
                match self.next_indent() {
                    Some(next) if next > indent => self.node(indent as isize)?,
                    Some(next) if next == indent && is_sequence_line(self.lines[self.at].text) => {
                        self.sequence(indent)?
                    }
                    _ => Value::Null,
                }
            } else {
                self.value(indent as isize, rest)?
            };
            if !self.closed(indent as isize) {
                return None;
            }
            entries.push((key, value));
        }
        Some(js_object(entries))
    }
}

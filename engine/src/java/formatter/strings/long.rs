use super::place::Lines;
use super::{DELIMITER, Replacement, is_string};
use crate::java::formatter::input::{Input, newlines};
use crate::java::formatter::syntax::{Node, NodeKind};
use regex::Regex;
use std::collections::VecDeque;
use std::sync::LazyLock;

pub struct Long<'n, 't> {
    pub input: &'n Input<'t>,
    pub nodes: &'n [(&'n Node<'t>, usize)],
    pub separator: &'n str,
    pub width: usize,
    pub is_palantir: bool,
}

/// The column as javac counts it, from 0, where a tab reaches to the next multiple of 8.
fn column(text: &str, position: usize) -> usize {
    let start = text[..position].rfind(['\r', '\n']).map_or(0, |at| at + 1);
    let step = |column: usize, sign: char| {
        if sign == '\t' {
            column / 8 * 8 + 8
        } else {
            column + sign.len_utf16()
        }
    };
    text[start..position].chars().fold(0, step)
}

fn line_end(text: &str, position: usize) -> usize {
    text[position..]
        .find(['\r', '\n'])
        .map_or(text.len(), |at| position + at)
}

/// The operands of a chain of `+`, from left to right.
pub fn operands<'n, 't>(chain: &'n Node<'t>) -> Vec<&'n Node<'t>> {
    let mut found = Vec::new();
    let mut left = vec![chain];
    while let Some(node) = left.pop() {
        match &node.kind {
            NodeKind::Binary("+", first, last) => left.extend([&**last, first]),
            _ => found.push(node),
        }
    }
    found
}

/// Whether a sum is an operand of another operator. javac joins the strings of a sum only when it stands alone, so the
/// original sees other code than before once it has split a literal there, and fails.
fn has_operator(parent: &NodeKind) -> bool {
    matches!(
        parent,
        NodeKind::Unary(..)
            | NodeKind::Postfix(..)
            | NodeKind::Cast(..)
            | NodeKind::Binary(..)
            | NodeKind::InstanceOf(..)
            | NodeKind::Reference { .. }
    )
}

fn escaped_breaks(text: &[char]) -> usize {
    let has = |at: usize, sign| text.get(at) == Some(&'\\') && text.get(at + 1) == Some(&sign);
    let first = if has(0, 'r') { 2 } else { 0 };
    first + if has(0, 'n') { 2 } else { 0 }
}

/// The words of string literals, each with the space before it.
fn words(literals: &[&str]) -> VecDeque<String> {
    let mut found = VecDeque::new();
    let mut word = String::new();
    for literal in literals {
        let text: Vec<char> = literal.chars().collect();
        let mut start = 0;
        let mut at = 0;
        while at < text.len() {
            let is_tab = text[at] == '\\' && text.get(at + 1) == Some(&'t');
            if !newlines::is_space(text[at]) && !is_tab {
                if escaped_breaks(&text[at..]) == 0 {
                    at += 1;
                    continue;
                }
                while at < text.len() && escaped_breaks(&text[at..]) > 0 {
                    at += escaped_breaks(&text[at..]);
                }
            }
            word.extend(&text[start..at]);
            found.push_back(std::mem::take(&mut word));
            start = at;
            at += 1;
        }
        if !word.is_empty() {
            found.push_back(std::mem::take(&mut word));
        }
        word.extend(&text[start..]);
    }
    if !word.is_empty() {
        found.push_back(word);
    }
    found
}

/// The columns that the lines of a chain have.
struct Room {
    width: i64,
    /// What the signs of the code behind the last line take.
    trailing: i64,
    /// What the lines after the first have more. Nothing when no line starts the chain.
    more: Option<i64>,
    /// Whether a line may be full.
    is_strict: bool,
}

/// The words in lines. The trailing signs of the code go behind the last one, and lines after the first of a chain
/// start with `+ `.
fn filled(mut words: VecDeque<String>, mut room: Room) -> Vec<String> {
    let length = |text: &str| i64::try_from(newlines::width(text)).unwrap_or(i64::MAX / 2);
    let mut lines = Vec::new();
    while !words.is_empty() {
        if words.iter().map(|word| length(word)).sum::<i64>() <= room.width {
            room.width -= room.trailing;
        }
        let mut line = String::new();
        let fits = |line: &str, word: &str| {
            length(line) <= 4 || length(line) + length(word) + i64::from(room.is_strict) <= room.width
        };
        while let Some(word) = words.pop_front_if(|word| fits(&line, word)) {
            line.push_str(&word);
            if word.ends_with("\\n") || word.ends_with("\\r") {
                break;
            }
        }
        lines.push(line);
        room.width += room.more.take().unwrap_or(0);
    }
    lines
}

/// Whether a line ends inside of an escape. The original takes the `\t` in `\\t` for a tab, breaks the line before
/// it, and then fails on what it wrote.
fn is_cut_in_escape(line: &str) -> bool {
    (line.len() - line.trim_end_matches('\\').len()) % 2 == 1
}

/// Whether the octal escape at the end of a literal would take in the first digit of the next one.
fn is_octal_continued(pair: &[&str]) -> bool {
    static OCTAL_END: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:[^\\]|\\.)*\\(?:[0-3]?[0-7])$").expect("pattern"));
    pair[1].starts_with(|sign| matches!(sign, '0'..='7')) && OCTAL_END.is_match(pair[0])
}

impl<'n, 't> Long<'n, 't> {
    /// Whether the literal has a member selected on it, as in `"text".length()`.
    fn is_selected_on(&self, at: usize) -> bool {
        let (node, parent) = self.nodes[at];
        match &self.nodes[parent].0.kind {
            NodeKind::Select(on, _) | NodeKind::Call { on: Some(on), .. } => std::ptr::eq(&**on, node),
            _ => false,
        }
    }

    fn lines(&self) -> Lines<'n, 't> {
        Lines {
            input: self.input,
            nodes: self.nodes,
        }
    }

    fn is_joined(&self, first: &Node, last: &Node) -> bool {
        let between = &self.input.text[first.end..last.start];
        is_string(self.input, last)
            && is_string(self.input, first)
            && between
                .chars()
                .all(|sign| newlines::is_space(sign) || matches!(sign, '"' | '+'))
    }

    /// The whole sum that a literal is in, or the literal itself.
    fn sum(&self, at: usize) -> usize {
        let mut top = at;
        while matches!(self.nodes[self.nodes[top].1].0.kind, NodeKind::Binary("+", ..)) {
            top = self.nodes[top].1;
        }
        top
    }

    /// The literals around one in its chain that can be written again with it, and whether they start the chain.
    fn group(&self, at: usize) -> Option<(Vec<&'n Node<'t>>, bool)> {
        let top = self.sum(at);
        let operands = operands(self.nodes[top].0);
        let place = operands.iter().position(|node| std::ptr::eq(*node, self.nodes[at].0))?;
        let mut start = place;
        while start > 0 && self.is_joined(operands[start - 1], operands[start]) {
            start -= 1;
        }
        let mut end = place + 1;
        while end < operands.len() && self.is_joined(operands[end - 1], operands[end]) {
            end += 1;
        }
        Some((operands[start..end].to_vec(), start == 0))
    }

    /// The literal at a place written again when its line is too long. The outer option is empty when it is not
    /// certain what the original does.
    pub fn wrapped(&self, at: usize) -> Option<Option<Replacement>> {
        let text = self.input.text;
        if self.is_selected_on(at) || column(text, line_end(text, self.nodes[at].0.end)) <= self.width {
            return Some(None);
        }
        let (group, is_first) = self.group(at)?;
        let source = |node: &&Node| &text[node.start..node.end];
        if group.iter().any(|node| source(node).starts_with(DELIMITER)) {
            return None;
        }
        let literals: Vec<&str> = group.iter().map(|node| &text[node.start + 1..node.end - 1]).collect();
        if literals.windows(2).any(is_octal_continued) {
            return None;
        }
        let (start, end) = (group.first()?.start, group.last()?.end);
        let first_column = column(text, start);
        let trailing = i64::try_from(newlines::width(&text[end..line_end(text, end)])).ok()?;
        let width = i64::try_from(self.width).ok()? - i64::try_from(first_column).ok()? - 2;
        let line_column = match self.is_palantir {
            true => column(text, self.lines().first_on_line(self.sum(at))),
            false => first_column,
        };
        let room = Room {
            width,
            trailing,
            more: is_first.then_some(i64::try_from(first_column - line_column.min(first_column)).ok()? - 6),
            is_strict: self.is_palantir,
        };
        let lines = filled(words(&literals), room);
        if lines.iter().any(|line| is_cut_in_escape(line)) {
            return None;
        }
        let indent = if is_first {
            line_column + 4
        } else {
            first_column.checked_sub(2)?
        };
        let joint = format!("\"{}{}+ \"", self.separator, " ".repeat(indent));
        let written = format!("\"{}\"", lines.join(&joint));
        let is_operand = has_operator(&self.nodes[self.nodes[self.sum(at)].1].0.kind);
        if is_operand && written != text[start..end] {
            return None;
        }
        Some(Some(Replacement {
            start,
            end,
            text: written,
        }))
    }
}

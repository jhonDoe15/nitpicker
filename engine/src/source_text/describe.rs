use super::language::Language;
use super::layout::{DEDENT, INDENT, Kind, NEWLINE, Token};
use crate::source_align;
use std::collections::{HashMap, HashSet};

const SCOPE_SEPARATOR: &str = "\u{3}";
const MAX_LINE_EDITS: usize = 1000;

#[derive(Debug)]
pub struct Line {
    pub scope: String,
    pub level: usize,
    pub tokens: Vec<String>,
    pub key: String,
}

#[derive(Default)]
struct State {
    stack: Vec<String>,
    header: Vec<String>,
    lines: Vec<Option<Line>>,
    line_start: bool,
    pending: Option<String>,
}

impl State {
    fn describe(&mut self, token: &Token, scope: String, level: usize) {
        if self.lines.len() <= token.line {
            self.lines.resize_with(token.line + 1, || None);
        }
        let current = self.lines[token.line].get_or_insert_with(|| Line {
            scope: scope.clone(),
            level,
            tokens: Vec::new(),
            key: String::new(),
        });
        if level > current.level {
            current.scope = scope;
            current.level = level;
        }
        current.tokens.push(token.text.clone());
    }

    fn python(&mut self, tokens: &[Token], index: usize) {
        let token = &tokens[index];
        if token.text == INDENT {
            let header = self.pending.take().unwrap_or_default();
            self.stack.push(header);
        }
        if token.text == DEDENT {
            self.stack.pop();
        }
        if self.line_start && !matches!(token.kind, Kind::Comment | Kind::Layout) {
            self.line_start = false;
            self.pending = python_header(tokens, index);
        }
        self.line_start |= token.text == NEWLINE;
        let scope: Vec<&str> = self
            .stack
            .iter()
            .map(String::as_str)
            .chain([self.pending.as_deref().unwrap_or("")])
            .filter(|key| !key.is_empty())
            .collect();
        let level = self.stack.len();
        let scope = scope.join(SCOPE_SEPARATOR);
        self.describe(token, scope, level);
    }

    fn brace(&mut self, token: &Token) {
        if token.text == "{" {
            self.stack.push(self.header.join(" "));
        }
        self.describe(token, self.stack.join(SCOPE_SEPARATOR), self.stack.len());
        if token.text == "}" {
            self.stack.pop();
        }
        if ["{", "}", NEWLINE, ";"].contains(&token.text.as_str()) {
            self.header.clear();
        } else if token.kind != Kind::Comment {
            self.header.push(token.text.clone());
        }
    }
}

fn python_header(tokens: &[Token], start: usize) -> Option<String> {
    let first = &tokens[start];
    if !["def", "class", "async"].contains(&first.text.as_str()) {
        return None;
    }
    let end = tokens[start + 1..]
        .iter()
        .position(|token| ["(", ":", "[", NEWLINE].contains(&token.text.as_str()));
    let header = &tokens[start..end.map_or(tokens.len(), |at| start + 1 + at)];
    Some(
        header
            .iter()
            .map(|token| token.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    )
}

pub fn lines(tokens: &[Token], language: Language) -> Vec<Option<Line>> {
    let mut state = State {
        line_start: true,
        ..State::default()
    };
    for (index, token) in tokens.iter().enumerate() {
        match language {
            Language::Python => state.python(tokens, index),
            _ => state.brace(token),
        }
    }
    for line in state.lines.iter_mut().flatten() {
        let words = line
            .tokens
            .iter()
            .map(String::as_str)
            .filter(|text| !super::is_layout_marker(text));
        line.key = std::iter::once(line.level.to_string().as_str())
            .chain(words)
            .collect::<Vec<_>>()
            .join("\0");
    }
    state.lines
}

fn by_scope(lines: &[Option<Line>]) -> HashMap<&str, Vec<usize>> {
    let mut found: HashMap<&str, Vec<usize>> = HashMap::new();
    for (number, line) in lines.iter().enumerate() {
        if let Some(line) = line {
            found.entry(line.scope.as_str()).or_default().push(number);
        }
    }
    found
}

fn split_at(lines: &[usize], anchors: &HashSet<usize>) -> Vec<Vec<usize>> {
    let mut gaps = vec![Vec::new()];
    for line in lines {
        if anchors.contains(line) {
            gaps.push(Vec::new());
        } else if let Some(gap) = gaps.last_mut() {
            gap.push(*line);
        }
    }
    gaps
}

pub struct Sides<'a> {
    pub base: &'a [Option<Line>],
    pub head: &'a [Option<Line>],
    pub in_base: &'a HashSet<usize>,
    pub in_head: &'a HashSet<usize>,
}

fn keys<'a>(side: &'a [Option<Line>], lines: &[usize]) -> Vec<&'a str> {
    let key = |line: &usize| {
        side.get(*line)
            .and_then(Option::as_ref)
            .map_or("", |found| found.key.as_str())
    };
    lines.iter().map(key).collect()
}

fn match_scope(
    moved: &mut Vec<(usize, usize)>,
    sides: &Sides,
    anchor_of: &impl Fn(usize) -> i64,
    (base_lines, head_lines): (&[usize], &[usize]),
) {
    let in_scope: HashSet<usize> = head_lines.iter().copied().collect();
    let anchored = |line: &usize| {
        usize::try_from(anchor_of(*line))
            .ok()
            .filter(|head| in_scope.contains(head))
    };
    let anchors: Vec<usize> = base_lines
        .iter()
        .copied()
        .filter(|line| !sides.in_base.contains(line) && anchored(line).is_some())
        .collect();
    let head_anchors = anchors.iter().filter_map(|line| anchored(line)).collect();
    let head_gaps = split_at(head_lines, &head_anchors);
    let base_gaps = split_at(base_lines, &anchors.iter().copied().collect());
    for (index, gap) in base_gaps.iter().enumerate() {
        let left: Vec<usize> = gap
            .iter()
            .copied()
            .filter(|line| sides.in_base.contains(line))
            .collect();
        let right = head_gaps.get(index).into_iter().flatten().copied();
        let right: Vec<usize> = right.filter(|line| sides.in_head.contains(line)).collect();
        let pairs = source_align::tokens(&keys(sides.base, &left), &keys(sides.head, &right), MAX_LINE_EDITS);
        moved.extend(
            pairs
                .unwrap_or_default()
                .into_iter()
                .map(|(from, to)| (right[to], left[from])),
        );
    }
}

pub fn moved_lines(sides: &Sides, anchor_of: impl Fn(usize) -> i64) -> Vec<(usize, usize)> {
    let base = by_scope(sides.base);
    let head = by_scope(sides.head);
    let mut heads: Vec<usize> = sides.in_head.iter().copied().collect();
    heads.sort_unstable();
    let mut seen = HashSet::new();
    let mut moved = Vec::new();
    for line in heads {
        let Some(found) = sides.head.get(line).and_then(Option::as_ref) else {
            continue;
        };
        if !seen.insert(found.scope.as_str()) {
            continue;
        }
        if let (Some(base_lines), Some(head_lines)) = (base.get(found.scope.as_str()), head.get(found.scope.as_str())) {
            match_scope(&mut moved, sides, &anchor_of, (base_lines, head_lines));
        }
    }
    moved
}

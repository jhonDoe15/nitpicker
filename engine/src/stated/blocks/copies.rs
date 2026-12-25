use super::source::{cut, hash, lexed};
use crate::typescript::ParsedFile;
use std::ops::Range;

const CLONE_TOKENS: usize = 50;
const CLONE_LINES: u32 = 5;
const LONGEST_SIDE: usize = 200;
const COMPARED: usize = 60;

#[derive(Clone, Copy, Debug)]
pub struct Copied {
    hash: u32,
    from: u32,
    line: u32,
    end_line: u32,
}

struct Lexer<'t> {
    text: &'t str,
    at: usize,
    line: u32,
    found: Vec<Copied>,
}

impl Lexer<'_> {
    fn push(&mut self, length: usize) {
        let token = cut(self.text, self.at..self.at + length);
        let end_line = self.line + token.matches('\n').count() as u32;
        let written = hash(token);
        let folded = (written ^ (written >> 32)) as u32;
        self.found.push(Copied { hash: folded, from: self.at as u32, line: self.line, end_line });
        (self.at, self.line) = (self.at + length, end_line);
    }

    fn blank(&mut self) {
        let rest = cut(self.text, self.at..self.text.len());
        let length = rest.len() - rest.trim_start().len();
        self.line += rest[..length].matches('\n').count() as u32;
        self.at += length;
    }

    fn comment(&mut self, end: usize) {
        self.push(1);
        self.push(1);
        self.blank();
        while self.at + 2 < end {
            let rest = cut(self.text, self.at..end - 2);
            let blank = rest.len() - rest.trim_start().len();
            if blank == rest.len() {
                self.blank();
                break;
            }
            self.push(if blank > 0 { blank } else { rest.chars().next().map_or(1, char::len_utf8) });
            if blank > 0 {
                let last = self.found.len() - 1;
                self.found[last].hash = u32::MAX;
            }
        }
        while self.at < end {
            self.push(1);
        }
    }
}

fn quoted(rest: &str, quote: char) -> usize {
    let mut escaped = false;
    for (at, character) in rest.char_indices().skip(1) {
        match character {
            '\n' => return 1,
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            _ if character == quote => return at + 1,
            _ => {}
        }
    }
    1
}

fn run(rest: &str, held: impl Fn(char) -> bool) -> usize {
    rest.find(|character| !held(character)).unwrap_or(rest.len())
}

fn number(rest: &str) -> usize {
    let digits = |text: &str| run(text, |character| character.is_ascii_digit());
    let whole = digits(rest);
    if rest[whole..].starts_with('.') { whole + 1 + digits(cut(rest, whole + 1..rest.len())) } else { whole }
}

pub fn java(text: &str) -> Vec<Copied> {
    let mut lexer = Lexer { text, at: 0, line: 1, found: Vec::new() };
    loop {
        lexer.blank();
        let rest = cut(text, lexer.at..text.len());
        let Some(first) = rest.chars().next() else { return lexer.found };
        if let Some(comment) = rest.strip_prefix("/*") {
            let end = comment.find("*/").map_or(text.len(), |at| lexer.at + at + 4);
            if end < text.len() {
                lexer.comment(end);
                continue;
            }
        }
        let length = match first {
            '/' if rest.starts_with("//") => run(rest, |character| character != '\n'),
            '"' | '\'' => quoted(rest, first),
            '0'..='9' => number(rest),
            _ if first == '_' || first.is_alphanumeric() => {
                run(rest, |character| character == '_' || character.is_alphanumeric())
            }
            _ => first.len_utf8(),
        };
        lexer.push(length);
    }
}

pub fn script(file: &ParsedFile) -> Vec<Copied> {
    let mut lexer = Lexer { text: file.text, at: 0, line: 1, found: Vec::with_capacity(file.tokens.len()) };
    for token in lexed(file) {
        let (from, to) = (token.start() as usize, token.end() as usize);
        lexer.line += cut(file.text, lexer.at..from).matches('\n').count() as u32;
        lexer.at = from;
        lexer.push(to - from);
    }
    lexer.found
}

#[derive(Debug)]
pub struct Surroundings {
    file: usize,
    span: Range<usize>,
    tokens: Vec<Copied>,
    block: Range<usize>,
}

impl Surroundings {
    pub fn of(copied: &[Copied], file: usize, span: Range<usize>) -> Surroundings {
        let first = copied.partition_point(|token| (token.from as usize) < span.start);
        let last = copied.partition_point(|token| (token.from as usize) < span.end);
        let start = first.saturating_sub(LONGEST_SIDE);
        let end = copied.len().min(last + LONGEST_SIDE);
        Surroundings { file, span, tokens: copied[start..end].to_vec(), block: first - start..last - start }
    }

    fn own(&self) -> &[Copied] {
        &self.tokens[self.block.clone()]
    }

    fn before(&self) -> impl Iterator<Item = u32> + '_ {
        self.tokens[..self.block.start].iter().rev().map(|token| token.hash)
    }

    fn after(&self) -> impl Iterator<Item = u32> + '_ {
        self.tokens[self.block.end..].iter().map(|token| token.hash)
    }

    fn long(&self, before: usize, after: usize) -> bool {
        let (first, last) = (self.block.start - before, self.block.end + after - 1);
        let next = usize::from(last - first >= CLONE_TOKENS);
        let end = self.tokens.get(last + next).unwrap_or(&self.tokens[last]);
        end.end_line - self.tokens[first].line >= CLONE_LINES
    }

    fn cloned_with(&self, other: &Surroundings) -> bool {
        if self.file == other.file && self.span.start < other.span.end && other.span.start < self.span.end {
            return false;
        }
        let same = |(one, two): &(u32, u32)| one == two;
        let core = self.own().iter().map(|token| token.hash);
        if !core.eq(other.own().iter().map(|token| token.hash)) {
            return false;
        }
        let before = self.before().zip(other.before()).take_while(same).count();
        let after = self.after().zip(other.after()).take_while(same).count();
        let enough = before + after + self.block.len() >= CLONE_TOKENS;
        enough && (self.long(before, after) || other.long(before, after))
    }
}

pub fn cloned(places: &[&Surroundings]) -> Vec<bool> {
    let mut found = vec![false; places.len()];
    let mut order: Vec<usize> = (0..places.len()).collect();
    let mut compare = |order: &[usize]| {
        for (at, one) in order.iter().enumerate() {
            for other in order[at + 1..].iter().take(COMPARED) {
                if !(found[*one] && found[*other]) && places[*one].cloned_with(places[*other]) {
                    (found[*one], found[*other]) = (true, true);
                }
            }
        }
    };
    order.sort_by(|one, other| places[*one].after().cmp(places[*other].after()));
    compare(&order);
    if places.len() > COMPARED {
        order.sort_by(|one, other| places[*one].before().cmp(places[*other].before()));
        compare(&order);
    }
    found
}

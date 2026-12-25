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
    code: bool,
}

struct Lexer<'t> {
    text: &'t str,
    at: usize,
    line: u32,
    found: Vec<Copied>,
}

impl Lexer<'_> {
    fn push(&mut self, length: usize, code: bool) {
        let token = cut(self.text, self.at..self.at + length);
        let end_line = self.line + token.matches('\n').count() as u32;
        let written = hash(token);
        let folded = (written ^ (written >> 32)) as u32;
        self.found.push(Copied {
            hash: folded,
            from: self.at as u32,
            line: self.line,
            end_line,
            code,
        });
        (self.at, self.line) = (self.at + length, end_line);
    }

    fn blank(&mut self) {
        let rest = cut(self.text, self.at..self.text.len());
        let length = rest.len() - rest.trim_start().len();
        self.line += rest[..length].matches('\n').count() as u32;
        self.at += length;
    }

    fn comment(&mut self, end: usize) {
        self.push("/*".len(), false);
        while self.at + "*/".len() < end {
            let rest = cut(self.text, self.at..end);
            match rest.chars().next() {
                Some('\n') => (self.at, self.line) = (self.at + 1, self.line + 1),
                Some('\r') | None => self.at += 1,
                Some(character) => self.push(character.len_utf8(), false),
            }
        }
        self.push("*/".len(), false);
    }

    fn done(mut self) -> Vec<Copied> {
        let mut closes = false;
        for token in self.found.iter_mut().rev().filter(|token| token.code) {
            let first = self.text.as_bytes()[token.from as usize];
            token.code = first != b',' || !closes;
            closes = matches!(first, b')' | b']' | b'}' | b'>');
        }
        self.found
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
    if rest[whole..].starts_with('.') {
        whole + 1 + digits(cut(rest, whole + 1..rest.len()))
    } else {
        whole
    }
}

pub fn java(text: &str) -> Vec<Copied> {
    let mut lexer = Lexer {
        text,
        at: 0,
        line: 1,
        found: Vec::new(),
    };
    loop {
        lexer.blank();
        let rest = cut(text, lexer.at..text.len());
        let Some(first) = rest.chars().next() else {
            return lexer.done();
        };
        if let Some(length) = rest.strip_prefix("/*").and_then(|comment| comment.find("*/")) {
            lexer.comment(lexer.at + "/*".len() + length + "*/".len());
            continue;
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
        lexer.push(length, !rest.starts_with("//"));
    }
}

pub fn script(file: &ParsedFile) -> Vec<Copied> {
    let mut lexer = Lexer {
        text: file.text,
        at: 0,
        line: 1,
        found: Vec::with_capacity(file.tokens.len()),
    };
    for token in lexed(file) {
        let (from, to) = (token.start() as usize, token.end() as usize);
        lexer.line += cut(file.text, lexer.at..from).matches('\n').count() as u32;
        lexer.at = from;
        lexer.push(to - from, true);
    }
    lexer.done()
}

#[derive(Debug)]
pub struct Surroundings {
    file: usize,
    span: Range<usize>,
    tokens: Vec<Copied>,
    block: Range<usize>,
    code: Vec<usize>,
}

impl Surroundings {
    pub fn of(copied: &[Copied], file: usize, span: Range<usize>) -> Surroundings {
        let first = copied.partition_point(|token| (token.from as usize) < span.start);
        let last = copied.partition_point(|token| (token.from as usize) < span.end);
        let start = first.saturating_sub(LONGEST_SIDE);
        let end = copied.len().min(last + LONGEST_SIDE);
        let (tokens, block) = (copied[start..end].to_vec(), first - start..last - start);
        let code = block.clone().filter(|at| tokens[*at].code).collect();
        Surroundings {
            file,
            span,
            tokens,
            block,
            code,
        }
    }

    fn before(&self) -> impl Iterator<Item = u32> + '_ {
        self.tokens[..self.block.start].iter().rev().map(|token| token.hash)
    }

    fn after(&self) -> impl Iterator<Item = u32> + '_ {
        self.tokens[self.block.end..].iter().map(|token| token.hash)
    }

    fn long(&self, run: &Range<usize>) -> bool {
        let last = run.end - 1;
        let next = usize::from(run.len() > CLONE_TOKENS);
        let end = self.tokens.get(last + next).unwrap_or(&self.tokens[last]);
        end.end_line - self.tokens[run.start].line >= CLONE_LINES
    }

    fn run(&self, at: usize, other: &Surroundings, other_at: usize) -> (usize, usize) {
        let same = |(one, two): &(&Copied, &Copied)| one.hash == two.hash;
        let (one, two) = (self.tokens.split_at(at), other.tokens.split_at(other_at));
        let before = one.0.iter().rev().zip(two.0.iter().rev()).take_while(same).count();
        (before, one.1.iter().zip(two.1).take_while(same).count())
    }

    fn cloned_with(&self, other: &Surroundings) -> bool {
        if self.file == other.file && self.span.start < other.span.end && other.span.start < self.span.end {
            return false;
        }
        let (mut compared, mut other_compared) = (0, 0);
        for (at, other_at) in self.code.iter().copied().zip(other.code.iter().copied()) {
            if at < compared && compared - at + other_at == other_compared {
                continue;
            }
            let (before, after) = self.run(at, other, other_at);
            (compared, other_compared) = (at + after, other_at + after);
            let (run, other_run) = (at - before..compared, other_at - before..other_compared);
            if after > 0 && run.len() >= CLONE_TOKENS && (self.long(&run) || other.long(&other_run)) {
                return true;
            }
        }
        false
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

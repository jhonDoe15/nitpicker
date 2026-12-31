use super::Blank;
use crate::java::formatter::input::{Input, newlines};
use std::collections::HashMap;

/// The printed lines. Reads along in the input to tell where blank lines were.
pub struct Output<'i, 't> {
    input: &'i Input<'t>,
    blanks: &'i HashMap<usize, Blank>,
    taken: &'i [bool],
    lines: Vec<String>,
    line: String,
    spaces: String,
    pending: usize,
    input_line: usize,
    last: Option<usize>,
    is_palantir: bool,
}

impl<'i, 't> Output<'i, 't> {
    pub fn new(input: &'i Input<'t>, blanks: &'i HashMap<usize, Blank>, taken: &'i [bool], is_palantir: bool) -> Self {
        let (lines, line, spaces) = (Vec::new(), String::new(), String::new());
        Output {
            input,
            blanks,
            taken,
            lines,
            line,
            spaces,
            pending: 0,
            input_line: 0,
            last: None,
            is_palantir,
        }
    }

    pub fn indent(&mut self, columns: usize) {
        self.spaces.extend(std::iter::repeat_n(' ', columns));
    }

    fn passes_blank_line(&mut self, first: usize) -> bool {
        let mut is_blank = false;
        while self.input_line < self.input.line_count {
            match self.input.line_range(self.input_line) {
                None => is_blank = true,
                Some((_, end)) if end <= first => {}
                Some(_) => break,
            }
            self.input_line += 1;
        }
        is_blank
    }

    /// Prints a text whose tokens and comments have the numbers of the range.
    pub fn append(&mut self, text: &str, range: Option<(usize, usize)>) {
        if let Some((first, _)) = range {
            let is_blank = self.passes_blank_line(first);
            let wanted = self.last.and_then(|last| self.blanks.get(&last)).unwrap_or(&Blank::No);
            let is_comment = text.starts_with("//") || text.starts_with("/*");
            let is_wanted = wanted.is_wanted(self.taken).unwrap_or(is_blank);
            let is_settled = is_comment && (is_blank || self.is_palantir);
            if if is_settled { is_blank } else { is_wanted } {
                self.pending += 1;
            }
        }
        if newlines::is_newline(text) {
            self.pending = self.pending.max(1);
            self.spaces.clear();
        } else {
            self.print(text);
        }
        if let Some((_, end)) = range {
            self.last = Some(end);
        }
    }

    fn print(&mut self, text: &str) {
        let mut characters = text.chars().peekable();
        while let Some(character) = characters.next() {
            match character {
                ' ' => self.spaces.push(character),
                '\t' if !self.is_palantir => self.spaces.push(character),
                '\r' | '\n' => {
                    if character == '\r' {
                        characters.next_if_eq(&'\n');
                    }
                    self.spaces.clear();
                    self.pending += 1;
                }
                _ => {
                    for _ in 0..std::mem::take(&mut self.pending) {
                        if !(self.lines.is_empty() && self.line.is_empty()) {
                            self.lines.push(std::mem::take(&mut self.line));
                        }
                    }
                    self.line.push_str(&self.spaces);
                    self.spaces.clear();
                    self.line.push(character);
                }
            }
        }
    }

    pub fn finished(mut self, separator: &str) -> String {
        if !self.line.chars().all(newlines::is_space) {
            self.lines.push(self.line);
        }
        let mut text = self.lines.join(separator);
        text.push_str(separator);
        text
    }
}

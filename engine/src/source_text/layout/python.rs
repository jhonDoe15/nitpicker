use super::{DEDENT, INDENT, Kind, Layout, Token};

const TAB_WIDTH: usize = 8;
const COMPOUND: [&str; 14] = [
    "if", "elif", "else", "for", "while", "try", "except", "finally", "with", "def", "class", "async", "match", "case",
];

struct Python<'a> {
    layout: Layout,
    lines: &'a [&'a str],
    stack: Vec<f64>,
    depth: usize,
    logical_start: bool,
    continued: bool,
    header: bool,
    lambdas: usize,
    colon_line: Option<usize>,
}

impl Python<'_> {
    fn indent_width(&self, line: usize) -> f64 {
        let text = line
            .checked_sub(1)
            .and_then(|at| self.lines.get(at))
            .copied()
            .unwrap_or("");
        let indent = text
            .chars()
            .take_while(|character| matches!(character, ' ' | '\t' | '\u{c}'));
        let width = indent.fold(0, |width, character| match character {
            '\u{c}' => 0,
            '\t' => (width + 1usize).div_ceil(TAB_WIDTH) * TAB_WIDTH,
            _ => width + 1,
        });
        width as f64
    }

    fn marker(&mut self, text: &str, line: usize) {
        self.layout.out.push(Token::new(Kind::Layout, text.to_string(), line));
    }

    fn indent(&mut self, line: usize) {
        let width = self.indent_width(line);
        while self.stack.last().is_some_and(|open| width < *open) {
            self.stack.pop();
            self.marker(DEDENT, line);
        }
        let innermost = self.stack.last().copied();
        if innermost.is_some_and(|open| width > open) {
            self.marker(INDENT, line);
        }
        if innermost.is_none_or(|open| width > open) {
            self.stack.push(width);
        }
    }

    fn break_logical_line(&mut self, token: &Token) {
        let Some(line) = self.layout.previous.as_ref().map(|previous| previous.line) else {
            return;
        };
        if !self.layout.starts_new_line(token) {
            return;
        }
        if self.depth == 0 && !self.continued {
            self.layout.newline(line, false);
            self.logical_start = true;
        }
        self.continued = false;
    }

    fn open_inline_body(&mut self, line: usize) {
        if self.colon_line == Some(line) {
            self.layout.newline(line, true);
            self.marker(INDENT, line);
            let innermost = self.stack.last().copied().unwrap_or(f64::NAN);
            self.stack.push(innermost + 0.5);
        }
        self.colon_line = None;
    }

    fn start_logical_line(&mut self, token: &Token) {
        if !self.logical_start {
            return;
        }
        self.logical_start = false;
        self.indent(token.line);
        self.header = token.kind == Kind::Word && COMPOUND.contains(&token.text.as_str());
        self.lambdas = 0;
    }

    fn add(&mut self, token: &Token) {
        let at_top = self.depth == 0;
        if at_top && token.is_op(&[";"]) {
            self.layout.newline(token.line, false);
            return;
        }
        self.layout.out.push(token.clone());
        self.lambdas += usize::from(at_top && token.kind == Kind::Word && token.text == "lambda");
        if at_top && self.header && token.is_op(&[":"]) {
            if self.lambdas > 0 {
                self.lambdas -= 1;
                return;
            }
            self.header = false;
            self.colon_line = Some(token.line);
        }
    }

    fn place(&mut self, token: Token) {
        if token.kind == Kind::Comment {
            self.layout.pending.push(token);
            return;
        }
        if token.kind == Kind::Continuation {
            self.continued = true;
            return;
        }
        self.break_logical_line(&token);
        self.layout.flush_comments();
        self.open_inline_body(token.line);
        self.start_logical_line(&token);
        self.add(&token);
        if token.is_op(&["(", "[", "{"]) {
            self.depth += 1;
        } else if token.is_op(&[")", "]", "}"]) {
            self.depth = self.depth.saturating_sub(1);
        }
        self.layout.previous = Some(token);
    }
}

pub fn python(tokens: Vec<Token>, lines: &[&str]) -> Vec<Token> {
    let mut state = Python {
        layout: Layout::default(),
        lines,
        stack: Vec::new(),
        depth: 0,
        logical_start: true,
        continued: false,
        header: false,
        lambdas: 0,
        colon_line: None,
    };
    for token in tokens {
        state.place(token);
    }
    if let Some(line) = state.layout.previous.as_ref().map(|previous| previous.line)
        && state.depth == 0
    {
        state.layout.newline(line, false);
    }
    state.layout.flush_comments();
    state.layout.out
}

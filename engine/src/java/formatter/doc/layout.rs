use super::{Break, Fill, Op, Opening, Output, ZERO, comments};
use crate::java::formatter::Options;
use crate::java::formatter::input::{Input, Kind, newlines};

/// How a text block starts. Its lines do not count for the width in palantir-java-format.
const DELIMITER: &str = "\"\"\"";
/// The width of what holds a line break.
const UNFIT: usize = 1000;

pub enum Doc {
    Level {
        opening: Opening,
        docs: Vec<usize>,
        one_line: bool,
    },
    Token(usize),
    Tok(usize, String),
    Space,
    Break {
        of: Break,
        new_indent: Option<usize>,
    },
}

#[derive(Clone, Copy)]
struct State {
    last_indent: i32,
    indent: i32,
    column: usize,
    must_break: bool,
}

/// The document of a text. Its columns depend on the breaks taken so far, so it is laid out from start to end once.
pub struct Layout<'i, 't> {
    pub input: &'i Input<'t>,
    pub options: Options,
    pub docs: Vec<Doc>,
    pub widths: Vec<usize>,
    pub taken: Vec<bool>,
}

impl<'i, 't> Layout<'i, 't> {
    pub fn new(input: &'i Input<'t>, options: Options, ops: &[Op], tags: usize) -> Option<Self> {
        let mut layout = Layout {
            input,
            options,
            docs: Vec::new(),
            widths: Vec::new(),
            taken: vec![false; tags],
        };
        layout.build(ops)?;
        layout.measure();
        Some(layout)
    }

    fn push(&mut self, doc: Doc) -> usize {
        self.docs.push(doc);
        self.docs.len() - 1
    }

    fn append(&mut self, level: usize, doc: usize) {
        if let Doc::Level { docs, .. } = &mut self.docs[level] {
            docs.push(doc);
        }
    }

    /// Levels close before they are part of their parent, and what stands between two breaks belongs to the level that
    /// was open at the first of them.
    fn build(&mut self, ops: &[Op]) -> Option<()> {
        let level = |opening| Doc::Level {
            opening,
            docs: Vec::new(),
            one_line: false,
        };
        let mut stack = vec![self.push(level(ZERO.into()))];
        let mut current = stack[0];
        for op in ops {
            match *op {
                Op::Open(opening) => stack.push(self.push(level(opening))),
                Op::Close => {
                    let closed = stack.pop()?;
                    self.append(*stack.last()?, closed);
                }
                Op::Break(of) => {
                    current = *stack.last()?;
                    let doc = self.push(Doc::Break { of, new_indent: None });
                    self.append(current, doc);
                }
                Op::Token { token, .. } => {
                    let doc = self.push(Doc::Token(self.input.tokens[token].tok));
                    self.append(current, doc);
                }
                Op::Tok(tok) => {
                    let doc = self.push(Doc::Tok(tok, String::new()));
                    self.append(current, doc);
                }
                Op::Space => {
                    let doc = self.push(Doc::Space);
                    self.append(current, doc);
                }
            }
        }
        (stack.len() == 1).then_some(())
    }

    /// A level's documents may be made after it, so the levels are measured from the inside out.
    fn measure(&mut self) {
        self.widths = vec![0; self.docs.len()];
        let mut pending = vec![(0, false)];
        while let Some((doc, is_ready)) = pending.pop() {
            self.widths[doc] = match &self.docs[doc] {
                Doc::Level { docs, .. } if is_ready => self.width_of(docs),
                Doc::Level { docs, .. } => {
                    pending.push((doc, true));
                    pending.extend(docs.iter().map(|inner| (*inner, false)));
                    continue;
                }
                Doc::Token(tok) => match self.input.of(*tok) {
                    text if self.options.is_palantir && text.starts_with(DELIMITER) => DELIMITER.len(),
                    text if text.contains(['\n', '\r']) => UNFIT,
                    text => newlines::width(text),
                },
                Doc::Tok(tok, _) => self.tok_width(*tok),
                Doc::Space => 1,
                Doc::Break { of, .. } if of.fill == Fill::Forced => UNFIT,
                Doc::Break { of, .. } => of.flat.len(),
            };
        }
    }

    fn tok_width(&self, tok: usize) -> usize {
        let text = self.input.of(tok);
        let first = newlines::first_break(text);
        match self.input.toks[tok].kind {
            Kind::LineComment | Kind::BlockComment if first.is_some() => newlines::width(&text[..first.unwrap_or(0)]),
            Kind::LineComment if !text.starts_with("// ") => newlines::width(text) + 1,
            Kind::LineComment => newlines::width(text),
            Kind::BlockComment => newlines::width(&comments::flat(self.input, tok, &self.options)),
            _ if first.is_some() => UNFIT,
            _ => newlines::width(text),
        }
    }

    pub fn width_of(&self, docs: &[usize]) -> usize {
        docs.iter().map(|doc| self.widths[*doc]).sum::<usize>().min(UNFIT)
    }

    pub fn lay_out(&mut self) -> Option<()> {
        if self.options.is_palantir {
            return self.explore();
        }
        let start = State {
            last_indent: 0,
            indent: 0,
            column: 0,
            must_break: false,
        };
        self.compute(0, start);
        Some(())
    }

    fn compute(&mut self, doc: usize, state: State) -> State {
        let width = self.widths[doc];
        let next = State {
            column: state.column + width,
            ..state
        };
        match &mut self.docs[doc] {
            Doc::Level {
                opening,
                docs,
                one_line,
            } => {
                if next.column <= self.options.width {
                    *one_line = true;
                    return next;
                }
                let indent = state.indent.saturating_add(opening.indent.resolve(&self.taken));
                let docs = std::mem::take(docs);
                let inner = State {
                    last_indent: indent,
                    indent,
                    column: state.column,
                    must_break: false,
                };
                let broken = self.compute_broken(&docs, inner);
                if let Doc::Level { docs: own, .. } = &mut self.docs[doc] {
                    *own = docs;
                }
                State {
                    column: broken.column,
                    ..state
                }
            }
            Doc::Tok(tok, _) => {
                let tok = *tok;
                let text = comments::rewritten(self.input, tok, state.column, &self.options);
                let last = text.rfind(['\n', '\r']).map_or(0, |at| at + 1);
                let column = state.column + newlines::width(&text[last..]);
                self.docs[doc] = Doc::Tok(tok, text);
                State { column, ..state }
            }
            _ => next,
        }
    }

    fn compute_broken(&mut self, docs: &[usize], mut state: State) -> State {
        let is_break = |doc: &&usize| matches!(self.docs[**doc], Doc::Break { .. });
        let breaks: Vec<usize> = (0..docs.len()).filter(|at| is_break(&&docs[*at])).collect();
        let end = |next: Option<&usize>| next.copied().unwrap_or(docs.len());
        state = self.compute_split(None, &docs[..end(breaks.first())], state);
        for (at, opening) in breaks.iter().enumerate() {
            state = self.compute_split(Some(docs[*opening]), &docs[opening + 1..end(breaks.get(at + 1))], state);
        }
        state
    }

    fn compute_split(&mut self, opening: Option<usize>, split: &[usize], mut state: State) -> State {
        let limit = self.options.width;
        let width = self.width_of(split);
        if let Some(doc) = opening {
            let break_width = self.widths[doc];
            if let Doc::Break { of, new_indent } = &mut self.docs[doc] {
                let does_break =
                    of.fill == Fill::Unified || state.must_break || state.column + break_width + width > limit;
                if let Some(tag) = of.tag {
                    self.taken[tag] = does_break;
                }
                *new_indent = does_break.then(|| {
                    let indent = state.last_indent.saturating_add(of.indent.resolve(&self.taken));
                    usize::try_from(indent).unwrap_or(0)
                });
                state.column = new_indent.unwrap_or(state.column + of.flat.len());
            }
        }
        let is_roomy = state.column + width <= limit;
        state.must_break = false;
        for doc in split {
            state = self.compute(*doc, state);
        }
        state.must_break |= !is_roomy;
        state
    }

    /// Keeps what was chosen for a document. A comment that no level laid out stays as it is.
    pub fn settle(&mut self, doc: usize, is_one_line: bool, broken: Option<usize>, text: Option<String>) {
        match &mut self.docs[doc] {
            Doc::Level { one_line, .. } => *one_line = is_one_line,
            Doc::Break { new_indent, .. } => *new_indent = broken,
            Doc::Tok(tok, own) => *own = text.unwrap_or_else(|| comments::flat(self.input, *tok, &self.options)),
            _ => {}
        }
    }

    pub fn write(&self, output: &mut Output) {
        self.write_doc(0, output);
    }

    fn write_doc(&self, doc: usize, output: &mut Output) {
        let number = |tok: usize| self.input.toks[tok].index.map(|index| (index, index + 1));
        match &self.docs[doc] {
            Doc::Level { one_line: true, .. } => {
                let (mut text, mut range) = (String::new(), None);
                self.flatten(doc, &mut text, &mut range);
                output.append(&text, range);
            }
            Doc::Level { docs, .. } => docs.iter().for_each(|inner| self.write_doc(*inner, output)),
            Doc::Token(tok) => output.append(self.input.of(*tok), number(*tok)),
            Doc::Tok(tok, text) => output.append(text, number(*tok)),
            Doc::Space => output.append(" ", None),
            Doc::Break {
                new_indent: Some(indent),
                ..
            } => {
                output.append("\n", None);
                output.indent(*indent);
            }
            Doc::Break { of, .. } => output.append(of.flat, None),
        }
    }

    fn flatten(&self, doc: usize, text: &mut String, range: &mut Option<(usize, usize)>) {
        let tok = match &self.docs[doc] {
            Doc::Level { docs, .. } => return docs.iter().for_each(|inner| self.flatten(*inner, text, range)),
            Doc::Space => return text.push(' '),
            Doc::Break { of, .. } => return text.push_str(of.flat),
            Doc::Token(tok) => {
                text.push_str(self.input.of(*tok));
                *tok
            }
            Doc::Tok(tok, _) => {
                text.push_str(&comments::flat(self.input, *tok, &self.options));
                *tok
            }
        };
        if let Some(index) = self.input.toks[tok].index {
            *range = Some(range.map_or((index, index + 1), |(low, high)| (low.min(index), high.max(index + 1))));
        }
    }
}

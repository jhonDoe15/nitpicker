use super::slots::Slot;
use super::{Explorer, Manner, Opening, State};
use crate::java::formatter::doc::layout::Doc;
use crate::java::formatter::doc::{Break, Fill, comments};
use crate::java::formatter::input::newlines;

/// Up to this depth both breaking the level and leaving its start on the line are tried.
const DEPTH_TO_COMPARE: usize = 8;

impl Explorer<'_, '_, '_> {
    pub fn compute(&mut self, doc: usize, state: State) -> State {
        match &self.layout.docs[doc] {
            Doc::Level { opening, docs, .. } => self.compute_level(doc, *opening, docs, state),
            Doc::Tok(tok, _) => {
                let layout = self.layout;
                let text = comments::rewritten(layout.input, *tok, state.column, &layout.options);
                let last = text.rfind(['\n', '\r']).map_or(0, |at| at + 1);
                let column = state.column + newlines::width(&text[last..]);
                let lines = state.lines + newlines::count(&text) + 1;
                self.slots.set(Slot::Text(doc, Some(text)));
                State { column, lines, ..state }
            }
            _ => State {
                column: state.column + self.layout.widths[doc],
                ..state
            },
        }
    }

    fn compute_level(&mut self, level: usize, opening: Opening, docs: &[usize], state: State) -> State {
        if let Some(column) = self.fits(opening, docs, state.column) {
            self.slots.set(Slot::OneLine(level, true));
            return State { column, ..state };
        }
        self.levels_left = self.levels_left.saturating_sub(1);
        if self.levels_left == 0 {
            return state;
        }
        let inner = match opening.manner {
            Manner::Break => self.broken(level, state),
            Manner::BreakLast { .. } => self.break_last(level, state),
            Manner::InlineSuffix => {
                let inlined = self.attempt(|explorer| explorer.inlined_suffix(level, state, true));
                inlined.unwrap_or_else(|| self.broken(level, state))
            }
            Manner::InlinePrefix { keeps_indent } => {
                let mark = self.slots.mark();
                let broken = self.broken(level, state);
                self.inlined_prefix(level, state, (mark, broken), keeps_indent)
                    .unwrap_or(broken)
            }
        };
        state.after(inner)
    }

    /// Runs a try and takes its choices back when it comes to nothing.
    pub fn attempt(&mut self, run: impl FnOnce(&mut Self) -> Option<State>) -> Option<State> {
        let mark = self.slots.mark();
        let found = run(self);
        if found.is_none() {
            self.slots.undo(mark);
        }
        found
    }

    fn break_last(&mut self, level: usize, state: State) -> State {
        let start = state.without_indent();
        if self.depths[level] > DEPTH_TO_COMPARE {
            let inlined = self.attempt(|explorer| explorer.inlined_last(level, start, true));
            return inlined.unwrap_or_else(|| self.broken(level, state));
        }
        let mark = self.slots.mark();
        let broken = self.broken(level, state);
        let choices = self.slots.undo(mark);
        let inlined = self.attempt(|explorer| {
            let found = explorer.inlined_last(level, start, true);
            found.filter(|found| found.lines < broken.lines)
        });
        inlined.unwrap_or_else(|| {
            self.slots.redo(choices);
            broken
        })
    }

    /// The column behind the documents when they and all levels in them fit on the line.
    pub fn fits(&self, opening: Opening, docs: &[usize], column: usize) -> Option<usize> {
        let width = self.layout.options.width;
        if column + self.width(docs) > width {
            return None;
        }
        let mut column = column;
        let mut before_break = 0;
        for doc in docs {
            match &self.layout.docs[*doc] {
                Doc::Level { opening, docs, .. } => {
                    column = self.fits(*opening, docs, column)?;
                    continue;
                }
                Doc::Break { of, .. } if of.is_limited => before_break = column,
                _ => {}
            }
            column += self.layout.widths[*doc];
        }
        (opening.limit.is_none_or(|limit| before_break <= limit) && column <= width).then_some(column)
    }

    pub fn indented(&self, state: State, opening: Opening) -> State {
        State {
            indent: state.indent.saturating_add(opening.indent.resolve(&self.slots.taken)),
            must_break: false,
            ..state
        }
    }

    /// Lays a level out with its breaks taken where they have to be.
    pub fn broken(&mut self, level: usize, state: State) -> State {
        let Some((opening, docs)) = self.level(level) else {
            return state;
        };
        let mut state = self.indented(state, opening);
        let parts = self.parts(docs);
        if parts.len() > 1 {
            state.last_indent = state.indent;
        }
        for (opened, split) in parts {
            state = self.compute_split(opening, opened, split, state);
        }
        state
    }

    /// What stands between the breaks, each time with the break before it.
    pub fn parts<'d>(&self, docs: &'d [usize]) -> Vec<(Option<usize>, &'d [usize])> {
        let mut parts = Vec::new();
        let (mut opened, mut start) = (None, 0);
        for (at, doc) in docs.iter().enumerate().filter(|(_, doc)| self.is_break(**doc)) {
            parts.push((opened, &docs[start..at]));
            (opened, start) = (Some(*doc), at + 1);
        }
        parts.push((opened, &docs[start..]));
        parts
    }

    fn compute_split(&mut self, level: Opening, opened: Option<usize>, split: &[usize], mut state: State) -> State {
        let width = self.width(split);
        if let Some(doc) = opened
            && let Doc::Break { of, .. } = self.layout.docs[doc]
        {
            let does_break = of.fill != Fill::Independent
                || state.must_break
                || self.fits(level, split, state.column + of.flat.len()).is_none();
            state = self.compute_break(doc, of, does_break, state);
        }
        let is_roomy = state.column + width <= self.layout.options.width;
        state.must_break = false;
        for doc in split {
            state = self.compute(*doc, state);
        }
        state.must_break |= !is_roomy;
        state
    }

    pub fn compute_break(&mut self, doc: usize, of: Break, does_break: bool, state: State) -> State {
        if let Some(tag) = of.tag {
            self.slots.set(Slot::Taken(tag, does_break));
        }
        if !does_break {
            return State {
                column: state.column + of.flat.len(),
                ..state
            };
        }
        let indent = state.indent.saturating_add(of.indent.resolve(&self.slots.taken));
        let column = usize::try_from(indent).unwrap_or(0);
        self.slots.set(Slot::Broken(doc, Some(column)));
        State {
            last_indent: state.indent,
            column,
            lines: state.lines + 1,
            ..state
        }
    }
}

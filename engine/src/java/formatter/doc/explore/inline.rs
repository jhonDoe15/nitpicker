use super::{AsLast, Explorer, Manner, Opening, Start, State};
use crate::java::formatter::doc::layout::Doc;

impl Explorer<'_, '_, '_> {
    /// Leaves the start of a level on the line when that looks better than the level as it was `broken` since the mark:
    /// when a level in it had to break too, and a complex one is in it or it takes fewer lines. Nothing when it has to
    /// stay broken.
    pub fn inlined_prefix(
        &mut self,
        level: usize,
        state: State,
        (mark, broken): (usize, State),
        keeps_indent: bool,
    ) -> Option<State> {
        let (opening, docs) = self.level(level)?;
        let inner: Vec<usize> = docs.iter().copied().filter(|doc| self.is_filled_level(*doc)).collect();
        if inner.iter().all(|doc| self.slots.one_line[*doc]) {
            return Some(broken);
        }
        let last = inner.last().copied()?;
        let choices = self.slots.undo(mark);
        let is_complex = |doc: &usize| self.level(*doc).is_some_and(|(opening, _)| opening.is_complex);
        let has_complex = inner.iter().any(is_complex);
        let inlined = self.attempt(|explorer| {
            let place = docs.iter().position(|doc| *doc == last)?;
            let leading = explorer.width(&docs[..place]) + explorer.width_until_break(last, state);
            if state.column + leading > explorer.layout.options.width {
                return None;
            }
            let start = state.without_indent();
            let start = if keeps_indent {
                explorer.indented(start, opening)
            } else {
                start
            };
            let found = explorer.unbroken(docs, start);
            (has_complex || found.lines < broken.lines).then_some(found)
        });
        if inlined.is_none() {
            self.slots.redo(choices);
        }
        inlined
    }

    fn is_filled_level(&self, doc: usize) -> bool {
        matches!(self.layout.docs[doc], Doc::Level { .. }) && self.starts[doc] != Start::Empty
    }

    /// The width of what stands before the first place where a level can break.
    fn width_until_break(&self, level: usize, state: State) -> usize {
        let Some((opening, docs)) = self.level(level) else {
            return self.layout.widths[level];
        };
        if opening.keeps_first {
            let first = docs.first().map_or(0, |doc| self.layout.widths[*doc]);
            let available = i64::try_from(self.layout.options.width).unwrap_or(i64::MAX) - i64::from(state.indent);
            if i64::try_from(first).is_ok_and(|first| first <= available) {
                return first;
            }
        }
        let is_level = |doc: &&usize| matches!(self.layout.docs[**doc], Doc::Level { .. });
        let mut levels = docs.iter().take_while(is_level);
        if let Some(filled) = levels.find(|doc| self.starts[**doc] != Start::Empty) {
            return self.width_until_break(*filled, state);
        }
        let end = docs.iter().position(|doc| self.is_break(*doc)).unwrap_or(docs.len());
        self.width(&docs[..end])
    }

    /// Lays documents out with none of their own breaks taken; the levels in them may still break.
    fn unbroken(&mut self, docs: &[usize], mut state: State) -> State {
        for (opened, split) in self.parts(docs) {
            if let Some(doc) = opened
                && let Doc::Break { of, .. } = self.layout.docs[doc]
            {
                state = self.compute_break(doc, of, false, state);
            }
            let is_roomy = state.column + self.width(split) <= self.layout.options.width;
            state.must_break = false;
            for doc in split {
                state = self.compute(*doc, state);
            }
            state.must_break |= !is_roomy;
        }
        state
    }

    pub fn inlined_last(&mut self, level: usize, state: State, is_simple: bool) -> Option<State> {
        let (opening, docs) = self.level(level)?;
        let last = docs.len().checked_sub(1)?;
        self.inlined_inner(opening, docs, last, state, is_simple)
    }

    pub fn inlined_suffix(&mut self, level: usize, state: State, is_simple: bool) -> Option<State> {
        let (opening, docs) = self.level(level)?;
        let last = docs.len().checked_sub(2)?;
        self.inlined_inner(opening, docs, last, state, is_simple)
    }

    /// Leaves all of a level on the line but one of the levels in it, which breaks.
    fn inlined_inner(
        &mut self,
        opening: Opening,
        docs: &[usize],
        place: usize,
        state: State,
        is_simple: bool,
    ) -> Option<State> {
        let (inner, _) = self.level(docs[place])?;
        let (leading, trailing) = (&docs[..place], &docs[place + 1..]);
        if inner.as_last == AsLast::Never || self.fits(opening, leading, state.column).is_none() {
            return None;
        }
        let is_simple = is_simple && !opening.is_complex;
        let behind = self.unbroken(leading, state);
        if behind.lines != state.lines {
            return None;
        }
        let found = match inner.as_last {
            AsLast::Always => self.accepted(docs[place], behind),
            AsLast::Simple if is_simple => self.accepted(docs[place], behind),
            _ => self.inlined_deeper(docs[place], inner, behind, is_simple),
        }?;
        let column = self.fits(opening, trailing, found.column)?;
        Some(State { column, ..found })
    }

    fn accepted(&mut self, level: usize, state: State) -> Option<State> {
        let column = state.column + self.width_until_break(level, state);
        (column <= self.layout.options.width).then(|| self.compute(level, state))
    }

    /// Looks for the level that breaks inside of the last one.
    fn inlined_deeper(&mut self, level: usize, opening: Opening, state: State, is_simple: bool) -> Option<State> {
        let kept = |explorer: &Self, keeps_indent: bool| {
            if keeps_indent {
                explorer.indented(state, opening)
            } else {
                state
            }
        };
        match opening.manner {
            Manner::Break => None,
            Manner::BreakLast { keeps_indent } => self.inlined_last(level, kept(self, keeps_indent), is_simple),
            Manner::InlineSuffix => self.inlined_suffix(level, state, is_simple),
            Manner::InlinePrefix { keeps_indent } => {
                let last = self.level(level)?.1.last()?;
                if self.level(*last)?.0.as_last != AsLast::Always {
                    return None;
                }
                let start = kept(self, keeps_indent);
                let mark = self.slots.mark();
                let broken = self.broken(level, state);
                self.inlined_prefix(level, start, (mark, broken), keeps_indent)
            }
        }
    }
}

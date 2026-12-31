use super::calls::arrays::ARRAY;
use super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::tree::Id;

/// Where an expression stands.
#[derive(Clone)]
pub struct Place {
    /// The levels a part of the expression that starts a line stands at.
    pub levels: Levels,
    /// The levels of the statement around the expression, or of the arguments around it.
    pub base: Levels,
    /// Whether an assignment, a condition or an index moved the levels one step further.
    pub is_further: bool,
    /// Whether the expression is in the arguments of a call.
    pub is_argument: bool,
    /// The levels of a switch in the body of a lambda: on the line of other code, and at the start of a line.
    pub body: Option<(Levels, Levels)>,
    /// The levels of the arguments of a call whose closing parenthesis starts a line, one step after the call.
    pub beside: Option<Levels>,
}

impl Place {
    pub fn code(levels: Levels) -> Self {
        Place {
            base: levels.clone(),
            levels,
            is_further: false,
            is_argument: false,
            body: None,
            beside: None,
        }
    }

    pub fn argument(levels: Levels) -> Self {
        Place {
            base: levels.clone(),
            levels,
            is_further: false,
            is_argument: true,
            body: None,
            beside: None,
        }
    }
}

impl Indentation<'_, '_> {
    /// Lines between two offsets, after the first, stand at least at `level`; a line that starts with a closing
    /// parenthesis may stand as far left as the line that everything started on.
    pub fn wrapped(&self, from: usize, to: usize, level: usize) {
        for leader in self
            .leaders_between(from, to)
            .filter(|leader| self.line_of(*leader) != self.line(from))
        {
            self.wrapped_line(leader, level);
        }
    }

    /// The tokens that lines between two offsets start with, outside of blocks and declared arrays.
    pub fn leaders_between(&self, from: usize, to: usize) -> impl Iterator<Item = Id> {
        self.leaders[self.line(from)..=self.line(to.max(from + 1) - 1)]
            .iter()
            .flatten()
            .copied()
            .filter(move |leader| {
                let start = self.tree.token(*leader).start;
                start >= from
                    && start < to
                    && !self.is_in_body(*leader, from)
                    && !self.is_in_declared_array(*leader, from)
            })
    }

    /// The first token of a line stands at least at `level`, a closing parenthesis one wrap before it.
    pub fn wrapped_line(&self, leader: Id, level: usize) {
        let tree = self.tree;
        let above = tree.parent_kind(leader);
        let is_checked_itself = match tree.kind(leader) {
            "LITERAL_CASE" | "LITERAL_DEFAULT" => matches!(above, "CASE_GROUP" | "SWITCH_RULE"),
            kind => matches!(kind, "LITERAL_NEW" | "ARRAY_INIT" | "RCURLY"),
        };
        let is_closing = tree.kind(leader) == "RPAREN";
        let level = if is_closing { level.saturating_sub(WRAP) } else { level };
        if !is_checked_itself && self.column_of(leader) < level {
            let token = tree.token(leader);
            self.note(
                token.start,
                &tree.text[token.start..token.end],
                false,
                &Levels::one(level),
            );
        }
    }

    /// Whether a token is in the braces of the array that a declaration starting after an offset assigns.
    fn is_in_declared_array(&self, id: Id, from: usize) -> bool {
        let tree = self.tree;
        std::iter::successors(tree.parent(id), |at| tree.parent(*at))
            .take_while(|at| tree.token(*at).start >= from)
            .any(|at| {
                tree.kind(at) == "ANNOTATION_ARRAY_INIT" && self.is_annotated_first(at)
                    || tree.kind(at) == "ARRAY_INIT" && tree.parent(at).is_some_and(|parent| self.declares(parent))
            })
    }

    /// Whether an array is in an annotation that no other modifier stands before, or in one of a parameter.
    fn is_annotated_first(&self, id: Id) -> bool {
        let tree = self.tree;
        let mut above = std::iter::successors(tree.parent(id), |at| tree.parent(*at));
        let Some(annotation) = above.find(|at| tree.parent_kind(*at) == "MODIFIERS") else {
            return true;
        };
        let mut before = std::iter::successors(tree.previous(annotation), |at| tree.previous(*at));
        before.all(|modifier| tree.kind(modifier) == "ANNOTATION")
    }

    /// Whether a token holds the array that a declaration assigns: `= {}` or `= new X[] {}`.
    pub fn declares(&self, id: Id) -> bool {
        let tree = self.tree;
        let assign = match tree.kind(id) {
            "LITERAL_NEW" => self.above(id).filter(|_| tree.child(id, "ARRAY_INIT").is_some()),
            _ => Some(id),
        };
        assign.is_some_and(|assign| tree.kind(assign) == "ASSIGN" && tree.parent_kind(assign) == "VARIABLE_DEF")
    }

    /// Whether a token is in the braces of a block, a type or a switch that starts after an offset.
    fn is_in_body(&self, id: Id, from: usize) -> bool {
        let tree = self.tree;
        std::iter::successors(Some(id), |at| tree.parent(*at))
            .take_while(|at| self.start(*at) > from)
            .any(|at| {
                matches!(tree.kind(at), "SLIST" | "OBJBLOCK" | "LCURLY")
                    || tree.kind(at) == "AT" && tree.parent_kind(at) == "ANNOTATION_DEF"
                    || tree.kind(at) == "RCURLY" && tree.parent_kind(at) == "LITERAL_SWITCH"
            })
    }

    /// Notes for each line where the tokens of an expression start on it, leaving out what has checks of its own.
    fn line_starts(&self, id: Id, lines: &mut Vec<(usize, usize)>) {
        let token = self.tree.token(id);
        let is_checked_itself = matches!(self.tree.kind(id), "LITERAL_NEW" | "LITERAL_SWITCH") && !self.is_whole(id);
        let is_call = self.tree.kind(id) == "METHOD_CALL"
            || self.tree.kind(id) == "LAMBDA" && self.start_line(id) != self.line_of(id)
            || self.tree.kind(id) == "INDEX_OP" && self.tree.parent_kind(id) != "EXPR"
            || self.tree.kind(id) == "ANNOTATION_ARRAY_INIT";
        if (token.end > token.start || self.tree.kind(id) == "ELIST") && !is_checked_itself && !is_call {
            lines.push((self.line(token.start), token.start));
        }
        if matches!(
            self.tree.kind(id),
            "METHOD_CALL"
                | "LITERAL_NEW"
                | "LAMBDA"
                | "ARRAY_INIT"
                | "LITERAL_SWITCH"
                | "ANNOTATION_ARRAY_INIT"
                | "INDEX_OP"
        ) {
            return;
        }
        if self.tree.kind(id) == "VARIABLE_DEF" {
            let modifier = self
                .tree
                .child(id, "MODIFIERS")
                .and_then(|modifiers| self.tree.first(modifiers));
            let kind = self.tree.child(id, "TYPE").and_then(|kind| self.tree.first(kind));
            let start = self.tree.token(modifier.or(kind).unwrap_or(id)).start;
            lines.push((self.line(start), start));
            return;
        }
        for &child in self.tree.children(id) {
            self.line_starts(child, lines);
        }
    }

    pub fn lines(&self, id: Id) -> Vec<usize> {
        let mut lines = Vec::new();
        self.line_starts(id, &mut lines);
        lines.sort_unstable();
        lines.dedup_by_key(|(line, _)| *line);
        lines.into_iter().map(|(_, at)| at).collect()
    }

    pub fn at_least(&self, at: usize, subject: &str, levels: &Levels) {
        if self.is_line_start(at) && !levels.reaches(self.column(at)) {
            self.note(at, subject, true, levels);
        }
    }

    /// The first line of a statement stands at a level, the others at least one wrap further.
    pub fn stated(&self, id: Id, subject: &str, levels: &Levels, is_leading: bool) {
        let first = self.start(id);
        self.opening(first, subject, levels);
        let further = if is_leading || self.is_line_start(first) {
            levels.plus(WRAP)
        } else {
            levels.clone()
        };
        for at in self.lines(id) {
            if self.line(at) != self.line(first) {
                self.at_least(at, subject, &further);
            }
        }
    }

    /// The lines of a part of a statement stand at least at a level, and one wrap further after a first line that
    /// the part starts itself.
    pub fn part(&self, id: Id, subject: &str, levels: &Levels, wrap: usize) {
        let further = if self.is_line_start(self.start(id)) {
            levels.plus(wrap)
        } else {
            levels.clone()
        };
        self.led(id, subject, levels, &further);
    }

    /// The first line of a part of a statement stands at least at a level, the others at least at another.
    pub fn led(&self, id: Id, subject: &str, levels: &Levels, further: &Levels) {
        let lines = self.lines(id);
        let Some(&first) = lines.first() else { return };
        self.at_least(first, subject, levels);
        for &at in &lines[1..] {
            self.at_least(at, subject, further);
        }
    }

    /// Whether a token is a whole expression of a statement or an argument.
    fn is_whole(&self, id: Id) -> bool {
        self.tree.parent(id).is_some_and(|parent| {
            self.tree.kind(parent) == "EXPR" && !matches!(self.tree.parent_kind(parent), "INDEX_OP" | "ASSIGN")
        })
    }

    /// The closest token above that is more than a wrapper.
    pub fn above(&self, id: Id) -> Option<Id> {
        std::iter::successors(self.tree.parent(id), |above| self.tree.parent(*above))
            .find(|above| !matches!(self.tree.kind(*above), "EXPR" | "ELIST"))
    }

    /// Whether the parts of an assignment, a condition or an index stand one step further.
    fn moves(&self, id: Id, place: &Place) -> bool {
        let above = self.above(id).map_or("", |above| self.tree.kind(above));
        match self.tree.kind(id) {
            "ASSIGN" => !place.is_further,
            "QUESTION" => above != "INDEX_OP" && (above != "ASSIGN" || !place.is_further),
            _ => true,
        }
    }

    /// Checks the calls, lambdas, types and arrays inside an expression.
    pub fn nested(&self, id: Id, place: &Place) {
        for &child in self.tree.children(id) {
            self.inner(child, place);
        }
    }

    pub fn inner(&self, id: Id, place: &Place) {
        match self.tree.kind(id) {
            "METHOD_CALL" => self.inner_call(id, place),
            "LITERAL_NEW" => self.creation(id, place),
            "LAMBDA" => self.lambda(id, place),
            "ARRAY_INIT" => self.array(id, ARRAY),
            "LITERAL_SWITCH" if self.leads(id) => {
                self.switch(id, place.body.as_ref().map_or(&place.levels, |(_, leading)| leading))
            }
            "LITERAL_SWITCH" if place.is_argument => self.switch(id, &self.switch_levels(id, place)),
            "LITERAL_SWITCH" => self.switch(id, &place.base),
            "ASSIGN" | "QUESTION" | "INDEX_OP" if !place.is_argument && self.moves(id, place) => {
                if self.tree.kind(id) == "ASSIGN" && self.tree.parent_kind(id) != "VARIABLE_DEF" {
                    if let Some(target) = self.tree.first(id) {
                        self.inner(target, place);
                    }
                }
                if self.tree.kind(id) == "INDEX_OP" {
                    self.nested(id, &Place::code(place.base.plus(self.steps.basic)));
                    return;
                }
                self.nested(
                    id,
                    &Place {
                        is_further: true,
                        levels: place.levels.plus(WRAP),
                        ..place.clone()
                    },
                );
            }
            _ => self.nested(id, place),
        }
    }
}

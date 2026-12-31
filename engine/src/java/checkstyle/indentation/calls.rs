pub mod arrays;
mod creation;
mod lambda;

use super::expressions::Place;
use super::{Indentation, Levels, WRAP};
use crate::java::checkstyle::tree::Id;

impl Indentation<'_, '_> {
    fn receiver(&self, call: Id) -> Option<Id> {
        self.tree
            .first(call)
            .filter(|dot| self.tree.kind(*dot) == "DOT")
            .and_then(|dot| self.tree.first(dot))
    }

    /// The levels of a call in an expression. A call on another line than the call before it in the chain stands one
    /// step after the line of that call, or after that call itself when its closing parenthesis starts a line.
    fn inner_levels(&self, id: Id, place: &Place) -> Levels {
        let tree = self.tree;
        match self.receiver(id).map(|earlier| (tree.kind(earlier), earlier)) {
            Some(("METHOD_CALL", earlier)) if self.line_of(earlier) == self.line_of(id) => {
                match self
                    .receiver(earlier)
                    .filter(|first| tree.kind(*first) == "METHOD_CALL")
                {
                    Some(first) if self.line_of(first) != self.line_of(earlier) => {
                        self.after(first, place, &Levels::one(self.line_indent(first) + WRAP))
                    }
                    _ => Levels::one(self.line_indent(earlier)),
                }
            }
            Some(("METHOD_CALL", earlier)) => self.after(earlier, place, &self.arguments(earlier)),
            Some(("LITERAL_NEW", earlier)) if self.leads(earlier) => {
                let is_first = !place.is_further && !place.is_argument;
                place.levels.plus(if is_first { 2 * WRAP } else { WRAP })
            }
            Some(("LITERAL_NEW", earlier)) => Levels::one(self.line_indent(earlier) + WRAP),
            _ if place.body.is_some() || place.is_argument && self.is_line_start(self.start(id)) => {
                place.levels.clone()
            }
            _ if place.is_argument => {
                let is_beside = self.start_line(id) == self.line_of(id);
                if is_beside {
                    Levels::one(self.line_indent(id))
                } else {
                    place.levels.clone()
                }
            }
            _ => place.base.clone(),
        }
    }

    fn after(&self, earlier: Id, place: &Place, levels: &Levels) -> Levels {
        match self.tree.child(earlier, "RPAREN").filter(|close| self.leads(*close)) {
            Some(_) => levels.join(&self.inner_levels(earlier, place).plus(WRAP)),
            None => levels.clone(),
        }
    }

    /// The levels of a call: one step further when the second call of its chain starts a line of its own.
    fn callee_levels(&self, id: Id, levels: &Levels) -> Levels {
        let tree = self.tree;
        let calls = std::iter::successors(Some(id), |call| {
            self.receiver(*call)
                .filter(|receiver| tree.kind(*receiver) == "METHOD_CALL")
        });
        let chain: Vec<Id> = calls.collect();
        let first = chain[chain.len() - 1];
        let dots =
            std::iter::successors(tree.first(first), |dot| tree.first(*dot)).take_while(|dot| tree.kind(*dot) == "DOT");
        let dot = dots.last();
        let created = dot
            .and_then(|dot| tree.first(dot))
            .filter(|receiver| tree.kind(*receiver) == "LITERAL_NEW");
        let own = created.map_or_else(|| levels.clone(), |created| Levels::one(self.line_indent(created)));
        let is_level = created
            .and(dot)
            .is_some_and(|dot| levels.accepts(self.column_of(dot)) && own.accepts(self.column_of(dot)));
        let levels = if is_level { own.plus(WRAP) } else { own };
        let is_continued = chain.len() > 1
            && tree
                .child(first, "RPAREN")
                .is_some_and(|close| self.line_of(close) != self.line_of(chain[chain.len() - 2]));
        if is_continued { levels.plus(WRAP) } else { levels }
    }

    pub fn call(&self, id: Id, levels: &Levels) {
        let tree = self.tree;
        let own = self.callee_levels(id, levels);
        if let Some(callee) = tree.first(id) {
            self.rest(callee, "method call", &own);
        }
        self.token(id, "method call lparen", &own);
        let Some(arguments) = tree.child(id, "ELIST") else {
            return;
        };
        self.rest(arguments, "method call", &own.plus(self.steps.basic));
        let Some(close) = tree.child(id, "RPAREN") else { return };
        self.call_end(id, close, &own);
        if self.line_of(close) != self.line_of(id) {
            let start = self.start(id);
            let level = self.indent_at(self.line(start)) + WRAP;
            self.wrapped(start, tree.token(close).start, level);
            if tree.children(arguments).is_empty() && self.leads(close) && self.column_of(close) < level {
                self.note(tree.token(close).start, "ELIST", false, &Levels::one(level));
            }
        }
        self.inner_call(id, &Place::code(levels.clone()));
    }

    /// A call of another constructor, at the start of a constructor.
    pub fn constructor(&self, id: Id, name: &str, levels: &Levels) {
        let tree = self.tree;
        self.first_child(id, name, levels);
        let is_qualified = tree.first(id).is_some_and(|first| tree.kind(first) != "LPAREN");
        let own = if is_qualified {
            levels.clone()
        } else {
            Levels::one(self.indent_at(self.start_line(id)))
        };
        self.child_token(Some(id), "LPAREN", "method call lparen", &own);
        let inside = own.plus(self.steps.basic);
        if let Some(arguments) = tree.child(id, "ELIST") {
            self.rest(arguments, "method call", &inside);
        }
        if let (Some(open), Some(close)) = (tree.child(id, "LPAREN"), tree.child(id, "RPAREN")) {
            self.closing(open, close, "method call rparen", &own);
            if self.line_of(close) != self.line_of(open) {
                self.wrapped(
                    self.start(id),
                    tree.token(close).start,
                    self.indent_at(self.start_line(id)) + WRAP,
                );
            }
        }
        if let Some(arguments) = tree.child(id, "ELIST") {
            let beside = tree
                .child(id, "RPAREN")
                .filter(|close| self.leads(*close))
                .map(|_| levels.plus(WRAP));
            let line = tree.child(id, "LPAREN").unwrap_or(id);
            let levels = beside
                .iter()
                .fold(self.arguments(line), |levels, beside| levels.join(beside));
            self.nested(
                arguments,
                &Place {
                    beside,
                    ..Place::argument(levels)
                },
            );
        }
    }

    /// The arguments of an enum constant.
    pub fn constant(&self, id: Id, levels: &Levels) {
        if let Some(arguments) = self.tree.child(id, "ELIST") {
            self.nested(arguments, &Place::argument(levels.clone()));
        }
    }

    /// A closing parenthesis that starts its line stands at a level or right after the column of the opening one.
    pub fn closing(&self, open: Id, close: Id, subject: &str, levels: &Levels) {
        if self.column_of(close) != self.column_of(open) + 1 {
            self.token(close, subject, levels);
        }
    }

    /// The closing parenthesis of a call may also stand where the line of the call before it in the chain starts.
    fn call_end(&self, id: Id, close: Id, levels: &Levels) {
        let earlier = std::iter::successors(self.receiver(id), |inner| self.tree.first(*inner))
            .find(|inner| self.tree.kind(*inner) == "METHOD_CALL");
        let column = self.column_of(close);
        if earlier.is_none_or(|earlier| column != self.line_indent(earlier)) {
            self.closing(id, close, "method call rparen", levels);
        }
    }

    /// The levels of arguments that start a line, from the opening parenthesis.
    fn arguments(&self, open: Id) -> Levels {
        let line = self.line_indent(open);
        Levels::one(line + self.steps.basic).or(line + WRAP)
    }

    /// The levels of a switch in the arguments of a call that starts no line: those of the line of the call for an
    /// argument on it, and those of the arguments otherwise.
    pub fn switch_levels(&self, id: Id, place: &Place) -> Levels {
        let tree = self.tree;
        if let Some((levels, _)) = &place.body {
            return levels.clone();
        }
        let mut above = std::iter::successors(Some(id), |above| tree.parent(*above));
        let argument = above.find(|above| tree.parent_kind(*above) == "ELIST");
        let holder = argument
            .and_then(|argument| tree.parent(argument))
            .and_then(|list| tree.parent(list));
        match (argument, holder) {
            (Some(argument), Some(holder)) if self.start_line(argument) != self.line_of(holder) => place.levels.clone(),
            _ => Levels::one(self.line_indent(id)),
        }
    }

    /// The parts of a call. An argument on a line of its own stands one step after the line of the opening
    /// parenthesis, and also after the level of the call when the closing parenthesis starts a line.
    pub fn inner_call(&self, id: Id, place: &Place) {
        let tree = self.tree;
        if let Some(callee) = tree.first(id) {
            self.inner(callee, place);
        }
        let levels = self.arguments(id);
        let mut beside = None;
        if tree.child(id, "RPAREN").is_some_and(|close| self.leads(close)) {
            beside = Some(self.inner_levels(id, place).plus(WRAP));
        }
        if let Some(arguments) = tree.child(id, "ELIST") {
            let levels = beside.iter().fold(levels, |levels, beside| levels.join(beside));
            self.nested(
                arguments,
                &Place {
                    beside,
                    ..Place::argument(levels)
                },
            );
        }
    }

    /// The lines after the first of a part of a call.
    fn rest(&self, id: Id, subject: &str, levels: &Levels) {
        self.part(id, subject, levels, 0);
    }
}

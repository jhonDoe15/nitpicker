use super::{Layout, is_blank};
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const CHECK: &str = "whitespace.GenericWhitespaceCheck";
const FOLLOWED: &str = "is followed by whitespace.";
const SHOULD_FOLLOW: &str = "should followed by whitespace.";

impl Layout<'_, '_> {
    /// GenericWhitespace: the blanks around the angle brackets of generics.
    pub fn generic(&self, id: Id, report: &mut Report) {
        match self.tree.kind(id) {
            "GENERIC_START" => self.generic_start(id, report),
            "GENERIC_END" => self.generic_end(id, report),
            _ => {}
        }
    }

    fn generic_start(&self, id: Id, report: &mut Report) {
        let token = self.tree.token(id);
        if !self.starts_line(token.start) {
            match (self.stands_apart(id), self.is_blank_before(token.start)) {
                (true, false) => self.bracket(id, "is not preceded with whitespace.", report),
                (false, true) => self.bracket(id, "is preceded with whitespace.", report),
                _ => {}
            }
        }
        if self.char_at(token.end).is_some_and(is_blank) {
            self.bracket(id, FOLLOWED, report);
        }
    }

    /// Type parameters of a method, and the type arguments right after `new`, stand apart from the word before them.
    fn stands_apart(&self, id: Id) -> bool {
        let tree = self.tree;
        let Some(list) = tree.parent(id) else { return false };
        match tree.parent_kind(list) {
            "METHOD_DEF" | "CTOR_DEF" => tree.kind(list) == "TYPE_PARAMETERS",
            "LITERAL_NEW" => tree.previous(list).is_none(),
            _ => false,
        }
    }

    fn generic_end(&self, id: Id, report: &mut Report) {
        let token = self.tree.token(id);
        if self.char_before(token.start).is_some_and(is_blank) && !self.starts_line(token.start) {
            self.bracket(id, "is preceded with whitespace.", report);
        }
        let Some(next) = self.char_at(token.end) else { return };
        if self.is_nested(id) {
            if self.is_followed_when_nested(id, next) {
                self.bracket(id, FOLLOWED, report);
            } else if next == '&' && self.is_bound(id) {
                let message = "GenericWhitespace '&' is not preceded with whitespace.".to_string();
                self.report(token.start, CHECK, message, report);
            }
        } else if self.is_before_name_or_call(id) {
            if is_blank(next) {
                self.bracket(id, FOLLOWED, report);
            }
        } else if !is_blank(next) && !matches!(next, ')' | ';' | ',' | '[' | '.' | ':') {
            self.bracket(id, SHOULD_FOLLOW, report);
        }
    }

    /// Whether the bracket closes generics inside other generics.
    fn is_nested(&self, id: Id) -> bool {
        let mut above = self.tree.parent(id).and_then(|list| self.tree.parent(list));
        while let Some(id) = above {
            match self.tree.kind(id) {
                "TYPE_ARGUMENTS" | "TYPE_PARAMETERS" => return true,
                "EXPR" | "SLIST" | "OBJBLOCK" => return false,
                _ => above = self.tree.parent(id),
            }
        }
        false
    }

    /// Whether the generics stand before the `&` of a bound.
    fn is_bound(&self, id: Id) -> bool {
        let after = self.tree.parent(id).and_then(|list| self.tree.next(list));
        after.is_some_and(|after| self.tree.kind(after) == "TYPE_EXTENSION_AND")
    }

    /// Inside other generics only a space counts, and one blank may stand before the `&` of a bound.
    fn is_followed_when_nested(&self, id: Id, next: char) -> bool {
        match self.char_at(self.tree.token(id).end + next.len_utf8()) {
            Some('&') if self.is_bound(id) => false,
            Some(second) if self.is_bound(id) && is_blank(second) => is_blank(next),
            _ => next == ' ',
        }
    }

    /// Whether a method or type name, or the parenthesis of a call or a record, comes right after the generics.
    fn is_before_name_or_call(&self, id: Id) -> bool {
        let tree = self.tree;
        let Some(owner) = tree.parent(id).and_then(|list| tree.parent(list)) else {
            return false;
        };
        match tree.kind(owner) {
            "LITERAL_NEW" | "METHOD_REF" | "RECORD_DEF" => true,
            "DOT" => matches!(tree.parent_kind(owner), "METHOD_CALL" | "LITERAL_NEW"),
            "TYPE" => tree.parent_kind(owner) == "RECORD_PATTERN_DEF",
            _ => false,
        }
    }

    fn bracket(&self, id: Id, problem: &str, report: &mut Report) {
        let message = format!("GenericWhitespace '{}' {problem}", self.tree.text(id));
        self.report(self.tree.token(id).start, CHECK, message, report);
    }
}

use super::{Layout, is_blank};
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const METHOD_PAD: &[&str] = &[
    "CTOR_DEF",
    "METHOD_DEF",
    "CTOR_CALL",
    "SUPER_CTOR_CALL",
    "ENUM_CONSTANT_DEF",
    "RECORD_DEF",
    "RECORD_PATTERN_DEF",
    "LITERAL_NEW",
];

impl Layout<'_, '_> {
    /// WhitespaceAfter: a blank after separators, casts, `yield`, `case` and annotations.
    pub fn after(&self, id: Id, report: &mut Report) {
        let token = self.tree.token(id);
        let (at, name) = match token.kind {
            "TYPECAST" => {
                let Some(close) = self.tree.child(id, "RPAREN") else {
                    return;
                };
                (close, "typecast")
            }
            "ANNOTATIONS" => {
                let mut last = id;
                while let Some(inner) = self.tree.last(last) {
                    last = inner;
                }
                if last == id {
                    return;
                }
                (last, self.tree.text(last))
            }
            "COMMA" | "SEMI" | "ELLIPSIS" | "LITERAL_YIELD" | "LITERAL_CASE" => (id, self.tree.text(id)),
            _ => return,
        };
        let end = self.tree.token(at).end;
        let next = self.char_at(end);
        let ends_header = token.kind == "SEMI" && matches!(next, Some(';' | ')'));
        if !self.is_blank_at(end) && !ends_header {
            let message = format!("'{name}' is not followed by whitespace.");
            self.report(
                self.tree.token(at).start,
                "whitespace.WhitespaceAfterCheck",
                message,
                report,
            );
        }
    }

    /// NoWhitespaceBefore, and NoWhitespaceBeforeCaseDefaultColon for the colon of a `case` or `default`.
    pub fn no_blank_before(&self, id: Id, report: &mut Report) {
        let token = self.tree.token(id);
        let is_blank_before = self.char_before(token.start).is_some_and(is_blank);
        let check = match token.kind {
            "COLON" if matches!(self.tree.parent_kind(id), "LITERAL_CASE" | "LITERAL_DEFAULT") => {
                let is_below = |label: Id| self.line_of(label) != self.line(token.start);
                if !self.is_blank_before(token.start) && !self.tree.previous(id).is_some_and(is_below) {
                    return;
                }
                "NoWhitespaceBeforeCaseDefaultColonCheck"
            }
            "COMMA" | "SEMI" | "POST_INC" | "POST_DEC" | "DOT" | "LABELED_STAT" | "METHOD_REF" | "ELLIPSIS" => {
                let is_left_out = self.is_annotated_spread(id) || self.is_empty_section(self.tree.previous(id));
                if !is_blank_before || self.starts_line(token.start) || is_left_out {
                    return;
                }
                "NoWhitespaceBeforeCheck"
            }
            _ => return,
        };
        let message = format!("'{}' is preceded with whitespace.", self.tree.text(id));
        self.report(token.start, &format!("whitespace.{check}"), message, report);
    }

    /// An empty part of `for (;;)`, whose separators may stand apart.
    fn is_empty_section(&self, id: Option<Id>) -> bool {
        id.is_some_and(|id| {
            matches!(self.tree.kind(id), "FOR_INIT" | "FOR_CONDITION" | "FOR_ITERATOR") && self.tree.first(id).is_none()
        })
    }

    /// `String @Nullable ... names`: the blank belongs to the annotation.
    fn is_annotated_spread(&self, id: Id) -> bool {
        let tree = self.tree;
        tree.kind(id) == "ELLIPSIS"
            && tree
                .previous(id)
                .filter(|before| tree.kind(*before) == "TYPE")
                .is_some_and(|of| {
                    tree.children(of).iter().any(|child| {
                        let has_arguments = |annotation: &Id| tree.child(*annotation, "LPAREN").is_some();
                        tree.kind(*child) == "ANNOTATIONS"
                            && (tree.next(*child).is_none() || tree.children(*child).iter().any(has_arguments))
                    })
                })
    }

    /// MethodParamPad: no blank and no line break before the parenthesis of a parameter or argument list.
    pub fn method_parenthesis(&self, id: Id, report: &mut Report) {
        let kind = self.tree.kind(id);
        let open = match kind {
            "METHOD_CALL" => Some(id),
            _ if METHOD_PAD.contains(&kind) => self.tree.child(id, "LPAREN"),
            _ => None,
        };
        let Some(open) = open else { return };
        let start = self.tree.token(open).start;
        let message = if self.starts_line(start) {
            "'(' should be on the previous line."
        } else if self.is_blank_before(start) {
            "'(' is preceded with whitespace."
        } else {
            return;
        };
        self.report(start, "whitespace.MethodParamPadCheck", message.to_string(), report);
    }

    /// ParenPad: no blank inside parentheses, other than a line break.
    pub fn inside_parentheses(&self, id: Id, report: &mut Report) {
        let token = self.tree.token(id);
        let message = match token.kind {
            "LPAREN" | "METHOD_CALL" => {
                let rest = &self.tree.text[token.end..];
                let line = rest.split('\n').next().unwrap_or("");
                if self.is_empty_section(self.tree.next(id))
                    || !line.starts_with(is_blank)
                    || line.trim_end_matches('\r').is_empty()
                {
                    return;
                }
                "'(' is followed by whitespace."
            }
            "RPAREN" => {
                let closes_cast = self.tree.parent_kind(id) == "TYPECAST"
                    && self
                        .tree
                        .previous(id)
                        .is_some_and(|before| self.tree.kind(before) == "TYPE");
                let ends_resources = self
                    .tree
                    .previous(id)
                    .is_some_and(|before| self.tree.kind(before) == "SEMI");
                let is_exempt = closes_cast || ends_resources || self.is_empty_section(self.tree.previous(id));
                let is_padded = self.char_before(token.start).is_some_and(is_blank) && !self.starts_line(token.start);
                if is_exempt || !is_padded {
                    return;
                }
                "')' is preceded with whitespace."
            }
            _ => return,
        };
        self.report(token.start, "whitespace.ParenPadCheck", message.to_string(), report);
    }
}

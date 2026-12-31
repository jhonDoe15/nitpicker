use super::{Layout, is_blank};
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const LEFT: &str = "blocks.LeftCurlyCheck#LeftCurlyEol";
const NEW_LINE: &str = "blocks.LeftCurlyCheck#LeftCurlyNl";
const SAME: &str = "blocks.RightCurlyCheck#RightCurlySame";
const ALONE: &str = "blocks.RightCurlyCheck#RightCurlyAlone";
const NEXT_PART: &str = "should be on the same line as the next part of a multi-block statement (one that directly \
                         contains multiple blocks: if/else-if/else, do/while or try/catch/finally).";

impl Layout<'_, '_> {
    fn brace(&self, brace: Id, check: &str, problem: &str, report: &mut Report) {
        let at = self.tree.token(brace).start;
        let text = &self.tree.text[at..=at];
        let message = format!("'{text}' at column {} {problem}", self.column(at) + 1);
        self.report(at, check, message, report);
    }

    /// LeftCurly: an opening brace ends the line that its statement starts on, and the one of a `case X:` starts
    /// a line.
    pub fn left_curly(&self, id: Id, report: &mut Report) {
        let tree = self.tree;
        if self.is_case_block(id) {
            let token = tree.token(id);
            if !self.starts_line(token.start) && self.char_at(token.end) != Some('}') {
                self.brace(id, NEW_LINE, "should be on a new line.", report);
            }
            return;
        }
        let first = match (tree.kind(id), tree.parent_kind(id)) {
            ("SLIST", "INSTANCE_INIT" | "SLIST" | "LABELED_STAT" | "CASE_GROUP") => return,
            ("SLIST", _) => tree.first(id),
            ("LCURLY", "OBJBLOCK" | "LITERAL_SWITCH") => None,
            _ => return,
        };
        let token = tree.token(id);
        if self.starts_line(token.start) && self.char_at(token.end) != Some('}') {
            self.brace(id, LEFT, "should be on the previous line.", report);
        }
        if first.is_some_and(|first| tree.kind(first) != "RCURLY" && self.line_of(first) == self.line_of(id)) {
            self.brace(id, LEFT, "should have line break after.", report);
        }
    }

    /// Whether a block is the first statement after `case X:`.
    fn is_case_block(&self, id: Id) -> bool {
        let tree = self.tree;
        let Some(group) = tree.parent(id).filter(|_| tree.kind(id) == "SLIST") else {
            return false;
        };
        tree.kind(group) == "SLIST" && tree.parent_kind(group) == "CASE_GROUP" && tree.previous(id).is_none()
    }

    /// RightCurly: a closing brace joins the next part of its statement, or stands alone.
    pub fn right_curly(&self, id: Id, report: &mut Report) {
        if self.tree.kind(id) != "RCURLY" {
            return;
        }
        let Some(block) = self.tree.parent(id) else { return };
        match (self.tree.kind(block), self.tree.parent_kind(block)) {
            ("SLIST", "LITERAL_TRY" | "LITERAL_CATCH" | "LITERAL_IF" | "LITERAL_ELSE" | "LITERAL_DO") => {
                self.right_curly_same(id, block, report);
            }
            _ => {}
        }
        if self.stands_alone(block) && !self.ends_double_braces(id, block) && !self.is_alone(id) {
            self.brace(id, ALONE, "should be alone on a line.", report);
        }
    }

    /// The closing braces that stand alone: of a block with something in it, of a switch and of the last `catch`.
    fn stands_alone(&self, block: Id) -> bool {
        let tree = self.tree;
        let Some(parent) = tree.parent(block) else { return false };
        match tree.kind(parent) {
            _ if tree.kind(block) == "LITERAL_SWITCH" => !self.is_in_expression(block),
            _ if tree.kind(block) == "OBJBLOCK" => tree.kind(parent) != "LITERAL_NEW" && self.follows_comment(block),
            _ if tree.kind(block) != "SLIST" => false,
            "LITERAL_CATCH" => tree.next(parent).is_none(),
            "METHOD_DEF" | "CTOR_DEF" | "LITERAL_FOR" | "LITERAL_WHILE" | "STATIC_INIT" | "INSTANCE_INIT"
            | "COMPACT_CTOR_DEF" | "LITERAL_FINALLY" => !self.is_vacant(block),
            "SLIST" => self.is_case_block(block) && !self.is_vacant(block) && !self.is_in_expression(block),
            "SWITCH_RULE" => !self.is_vacant(block) && !self.is_in_expression(block),
            _ => false,
        }
    }

    /// The configuration leaves out the types whose opening brace has no comment before it.
    fn follows_comment(&self, block: Id) -> bool {
        let Some(mut before) = self.tree.previous(block) else {
            return false;
        };
        while let Some(last) = self.tree.last(before) {
            before = last;
        }
        let between = self.tree.token(before).end..self.tree.token(block).start;
        !self.tree.text[between].chars().all(is_blank)
    }

    fn is_in_expression(&self, id: Id) -> bool {
        std::iter::successors(self.tree.parent(id), |above| self.tree.parent(*above))
            .any(|above| self.tree.kind(above) == "EXPR")
    }

    /// `}};` at the end of a type that ends with an initializer, when the line after it goes on with the statement.
    fn ends_double_braces(&self, id: Id, block: Id) -> bool {
        let tree = self.tree;
        let Some(initializer) = tree
            .parent(block)
            .filter(|parent| tree.kind(*parent) == "INSTANCE_INIT")
        else {
            return false;
        };
        let after = tree.next(initializer).filter(|after| tree.kind(*after) == "RCURLY");
        let second = after
            .and_then(|after| self.following(after))
            .and_then(|next| self.following(next));
        self.starts_line(tree.token(id).start) && second.is_some_and(|second| self.line_of(second) != self.line_of(id))
    }

    /// The next token that is not inside this one.
    fn following(&self, id: Id) -> Option<Id> {
        std::iter::successors(Some(id), |at| self.tree.parent(*at)).find_map(|at| self.tree.next(at))
    }

    /// Whether a block holds neither statements nor comments.
    pub fn is_vacant(&self, block: Id) -> bool {
        let tree = self.tree;
        let inside = tree.token(block).end..tree.last(block).map_or(0, |brace| tree.token(brace).start);
        tree.children(block).len() == 1 && tree.text[inside].chars().all(is_blank)
    }

    fn is_alone(&self, id: Id) -> bool {
        let token = self.tree.token(id);
        self.starts_line(token.start) && !self.has_code_after(id)
    }

    /// Whether another token follows on the line.
    fn has_code_after(&self, id: Id) -> bool {
        self.following(id)
            .is_some_and(|next| self.line_of(next) == self.line_of(id))
    }

    fn right_curly_same(&self, id: Id, block: Id, report: &mut Report) {
        let tree = self.tree;
        let part = tree.parent(block).filter(|part| tree.kind(*part) == "LITERAL_CATCH");
        let next = part.map_or_else(|| tree.next(block), |part| tree.next(part));
        if part.is_some() && next.is_none() {
            return;
        }
        let line = self.line_of(id);
        let is_multi_line = self.line_of(block) != line;
        if is_multi_line && tree.previous(id).is_some_and(|before| self.line_of(before) == line) {
            self.brace(id, SAME, "should have line break before.", report);
        } else if next.is_some_and(|next| self.line_of(next) != line) {
            self.brace(id, SAME, NEXT_PART, report);
        } else if next.is_none()
            && (self.has_code_after(id) || is_multi_line && !self.starts_line(tree.token(id).start))
        {
            self.brace(id, SAME, "should be alone on a line.", report);
        }
    }
}

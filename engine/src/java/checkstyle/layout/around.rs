use super::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const CHECK: &str = "whitespace.WhitespaceAroundCheck";
const TOKENS: &[&str] = &[
    "ASSIGN",
    "BAND",
    "BAND_ASSIGN",
    "BOR",
    "BOR_ASSIGN",
    "BSR",
    "BSR_ASSIGN",
    "BXOR",
    "BXOR_ASSIGN",
    "COLON",
    "DIV",
    "DIV_ASSIGN",
    "DO_WHILE",
    "EQUAL",
    "GE",
    "GT",
    "LAMBDA",
    "LAND",
    "LCURLY",
    "LE",
    "LITERAL_ASSERT",
    "LITERAL_CATCH",
    "LITERAL_DO",
    "LITERAL_ELSE",
    "LITERAL_FINALLY",
    "LITERAL_FOR",
    "LITERAL_IF",
    "LITERAL_RETURN",
    "LITERAL_SWITCH",
    "LITERAL_SYNCHRONIZED",
    "LITERAL_TRY",
    "LITERAL_WHEN",
    "LITERAL_WHILE",
    "LOR",
    "LT",
    "MINUS",
    "MINUS_ASSIGN",
    "MOD",
    "MOD_ASSIGN",
    "NOT_EQUAL",
    "PLUS",
    "PLUS_ASSIGN",
    "QUESTION",
    "RCURLY",
    "SL",
    "SLIST",
    "SL_ASSIGN",
    "SR",
    "SR_ASSIGN",
    "STAR",
    "STAR_ASSIGN",
    "TYPE_EXTENSION_AND",
];

impl Layout<'_, '_> {
    /// WhitespaceAround: a blank on both sides of operators, braces and keywords.
    pub fn around(&self, id: Id, report: &mut Report) {
        let token = self.tree.token(id);
        if !TOKENS.contains(&token.kind) || token.end == token.start || self.is_exempt(id) {
            return;
        }
        let text = self.tree.text(id);
        if !self.is_blank_before(token.start) && !self.may_touch_previous(id) {
            let message = format!("WhitespaceAround: '{text}' is not preceded with whitespace.");
            self.report(token.start, CHECK, message, report);
        }
        if !self.is_blank_at(token.end) && !self.may_touch_next(id) {
            let message = format!(
                "WhitespaceAround: '{text}' is not followed by whitespace. Empty blocks                may only be \
                 represented as {{}} when not part of a multi-block statement (4.1.3)"
            );
            self.report(token.start, CHECK, message, report);
        }
    }

    fn is_exempt(&self, id: Id) -> bool {
        let tree = self.tree;
        let parent = tree.parent_kind(id);
        match tree.kind(id) {
            "COLON" => matches!(parent, "LITERAL_CASE" | "LITERAL_DEFAULT"),
            "STAR" => parent == "DOT",
            "LITERAL_SWITCH" => parent == "EXPR",
            "RCURLY" if matches!(parent, "ARRAY_INIT" | "ANNOTATION_ARRAY_INIT") => true,
            "LCURLY" | "SLIST" | "RCURLY" if self.is_empty_constructor(id) => tree.kind(id) == "RCURLY",
            "LCURLY" | "SLIST" | "RCURLY" => self.is_empty_allowed(id) || self.is_unreported_block(id),
            _ => false,
        }
    }

    /// An initializer may touch what stands before it, as in `{{`, and the brace after it, as in `}}`.
    fn may_touch_previous(&self, id: Id) -> bool {
        match self.tree.kind(id) {
            "SLIST" => self.is_initializer(id),
            "RCURLY" if self.tree.parent_kind(id) == "OBJBLOCK" => self
                .tree
                .previous(id)
                .is_some_and(|before| self.tree.kind(before) == "INSTANCE_INIT"),
            _ => false,
        }
    }

    fn is_initializer(&self, block: Id) -> bool {
        self.tree.parent_kind(block) == "INSTANCE_INIT"
    }

    fn is_in_last_initializer(&self, id: Id) -> bool {
        let block = self.tree.parent(id).filter(|block| self.is_initializer(*block));
        let after = block
            .and_then(|block| self.tree.parent(block))
            .and_then(|initializer| self.tree.next(initializer));
        after.is_some_and(|after| self.tree.kind(after) == "RCURLY")
    }

    fn may_touch_next(&self, id: Id) -> bool {
        let next = self.char_at(self.tree.token(id).end);
        match self.tree.kind(id) {
            _ if self.is_in_last_initializer(id) => true,
            "SLIST" => self.is_empty_constructor(id),
            "LCURLY" => self
                .tree
                .next(id)
                .is_some_and(|after| self.tree.kind(after) == "INSTANCE_INIT"),
            "RCURLY" => matches!(next, Some(')' | ';' | ',' | '.')),
            "LITERAL_RETURN" => next == Some(';'),
            _ => false,
        }
    }

    fn is_empty_constructor(&self, id: Id) -> bool {
        self.empty_block(id)
            .is_some_and(|block| matches!(self.tree.parent_kind(block), "CTOR_DEF" | "COMPACT_CTOR_DEF"))
    }

    /// The statements that the brace belongs to, when there are none.
    fn empty_block(&self, id: Id) -> Option<Id> {
        let tree = self.tree;
        let block = if tree.kind(id) == "SLIST" {
            Some(id)
        } else {
            tree.parent(id)
        };
        block.filter(|block| tree.kind(*block) == "SLIST" && tree.children(*block).len() == 1)
    }

    /// `{}` of a type, method, lambda, loop or switch.
    fn is_empty_allowed(&self, id: Id) -> bool {
        let tree = self.tree;
        let Some(block) = self.empty_block(id) else {
            return match tree.parent_kind(id) {
                "OBJBLOCK" => tree.parent(id).is_some_and(|types| tree.children(types).len() == 2),
                "LITERAL_SWITCH" => {
                    tree.next(id).is_some_and(|after| tree.kind(after) == "RCURLY")
                        || tree.previous(id).is_some_and(|before| tree.kind(before) == "LCURLY")
                }
                _ => false,
            };
        };
        match tree.parent_kind(block) {
            "METHOD_DEF" | "LAMBDA" | "LITERAL_FOR" | "LITERAL_WHILE" | "LITERAL_DO" | "SWITCH_RULE" => true,
            "SLIST" => tree
                .parent(block)
                .is_some_and(|group| tree.parent_kind(group) == "CASE_GROUP"),
            _ => false,
        }
    }

    /// The empty blocks without a comment that the configuration leaves out.
    fn is_unreported_block(&self, id: Id) -> bool {
        let tree = self.tree;
        let Some(block) = self.empty_block(id) else {
            return false;
        };
        if !self.is_vacant(block) {
            return false;
        }
        if tree.kind(id) == "RCURLY" {
            let mut above = tree.parent(block);
            while let Some(id) = above {
                if matches!(tree.kind(id), "STATIC_INIT" | "LITERAL_TRY" | "LITERAL_IF") {
                    return true;
                }
                above = tree.parent(id);
            }
            return false;
        }
        match tree.parent_kind(block) {
            "LITERAL_IF" | "LITERAL_ELSE" | "STATIC_INIT" => true,
            "LITERAL_TRY" => tree.next(block).is_none(),
            "LITERAL_CATCH" => tree.parent(block).is_some_and(|handler| tree.next(handler).is_none()),
            _ => false,
        }
    }
}

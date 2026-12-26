//! The types typed rules are likely to ask for in one file, so they can be asked for in one question.
use super::nodes::{NODE_LIST, NodeTable, ROOT};
use super::tables::kind::{
    ARROW_FUNCTION, AS_EXPRESSION, BINARY_EXPRESSION, CALL_EXPRESSION, CONDITIONAL_EXPRESSION,
    ELEMENT_ACCESS_EXPRESSION, EXPRESSION_STATEMENT, IDENTIFIER, IF_STATEMENT, PARAMETER, PREFIX_UNARY_EXPRESSION,
    PROPERTY_ACCESS_EXPRESSION, RETURN_STATEMENT, THIS_KEYWORD, TYPE_OF_EXPRESSION,
};

/// Single questions about a file before the rest of its likely nodes are asked for together. Files with
/// only a few questions are cheaper one by one.
const SINGLE_QUESTIONS: u32 = 4;

/// Counts the questions about the file being visited.
#[derive(Default)]
pub struct Ahead {
    asked: u32,
}

impl Ahead {
    /// Starts over, for the next file.
    pub fn restart(&mut self) {
        self.asked = 0;
    }

    /// Counts a question. True once for a file: when it is time to ask for the rest together.
    pub fn is_due(&mut self) -> bool {
        self.asked += 1;
        self.asked == SINGLE_QUESTIONS + 1
    }
}

/// The nodes rules mostly ask about: what is called, read from, passed, compared, tested or returned.
pub fn likely_nodes(table: &NodeTable) -> Vec<u32> {
    (ROOT + 1..table.count())
        .filter(|index| is_likely(table, *index))
        .collect()
}

fn is_likely(table: &NodeTable, index: u32) -> bool {
    let kind = table.kind(index);
    if kind == NODE_LIST || table.is_reparsed(index) {
        return false;
    }
    let owner = table.owner(index);
    match kind {
        ARROW_FUNCTION => table.kind(owner) == CALL_EXPRESSION,
        PARAMETER => table.kind(owner) == ARROW_FUNCTION,
        IDENTIFIER
        | THIS_KEYWORD
        | PROPERTY_ACCESS_EXPRESSION
        | ELEMENT_ACCESS_EXPRESSION
        | CALL_EXPRESSION
        | PREFIX_UNARY_EXPRESSION
        | BINARY_EXPRESSION => is_value_place(table, owner, index),
        _ => false,
    }
}

fn is_value_place(table: &NodeTable, owner: u32, index: u32) -> bool {
    match table.kind(owner) {
        PROPERTY_ACCESS_EXPRESSION => table.child(owner, "expression") == Some(index),
        CALL_EXPRESSION
        | ELEMENT_ACCESS_EXPRESSION
        | TYPE_OF_EXPRESSION
        | PREFIX_UNARY_EXPRESSION
        | BINARY_EXPRESSION
        | CONDITIONAL_EXPRESSION
        | AS_EXPRESSION
        | EXPRESSION_STATEMENT
        | IF_STATEMENT
        | RETURN_STATEMENT => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typescript::types::nodes::tests::table_with_children;
    use crate::typescript::types::tables::kind::{NUMERIC_LITERAL, SOURCE_FILE};

    #[test]
    fn asks_once_for_a_file_after_a_few_single_questions() {
        let mut ahead = Ahead::default();
        let due = |ahead: &mut Ahead| (1..=8).filter(|_| ahead.is_due()).count();
        assert!((1..=SINGLE_QUESTIONS).all(|_| !ahead.is_due()));
        assert!(ahead.is_due());
        assert_eq!(due(&mut ahead), 0);
        ahead.restart();
        assert_eq!(due(&mut ahead), 1);
    }

    #[test]
    fn takes_the_receiver_and_arguments_of_a_call_but_not_the_name_it_reads() {
        // `a.b(c, 1)`
        let table = table_with_children(&[
            (0, 0, 0, 0, 0),
            (SOURCE_FILE, 0, 9, 0, 0),
            (EXPRESSION_STATEMENT, 0, 9, 1, 1),
            (CALL_EXPRESSION, 0, 9, 2, 0b1001),
            (PROPERTY_ACCESS_EXPRESSION, 0, 3, 3, 0b101),
            (IDENTIFIER, 0, 1, 4, 0),
            (IDENTIFIER, 2, 3, 4, 0),
            (NODE_LIST, 4, 8, 3, 0),
            (IDENTIFIER, 4, 5, 7, 0),
            (NUMERIC_LITERAL, 6, 8, 7, 0),
        ]);
        assert_eq!(likely_nodes(&table), [3, 4, 5, 8]);
    }
}

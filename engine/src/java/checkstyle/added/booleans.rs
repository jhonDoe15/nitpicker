use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const LITERALS: &[&str] = &["LITERAL_TRUE", "LITERAL_FALSE"];
const PARENTHESES: &[&str] = &["LPAREN", "RPAREN"];

impl Layout<'_, '_> {
    /// SimplifyBooleanExpression: a boolean literal as an operand, or as the condition or both answers of a `?`.
    pub fn boolean_expression(&self, id: Id, report: &mut Report) {
        let is_simple = match self.tree.kind(id) {
            "EQUAL" | "NOT_EQUAL" | "LNOT" | "LAND" | "LOR" => {
                self.tree.children(id).iter().any(|child| self.is_literal(*child))
            }
            "QUESTION" => {
                let mut operands = self
                    .tree
                    .children(id)
                    .iter()
                    .filter(|child| {
                        !PARENTHESES.contains(&self.tree.kind(**child)) && self.tree.kind(**child) != "COLON"
                    })
                    .map(|child| self.is_literal(*child));
                operands.next() == Some(true) || operands.all(|is_literal| is_literal)
            }
            _ => false,
        };
        if is_simple {
            let check = "coding.SimplifyBooleanExpressionCheck";
            self.report_token(id, check, "Expression can be simplified.", report);
        }
    }

    /// SimplifyBooleanReturn: an `if` whose two branches start by returning a boolean literal.
    pub fn boolean_return(&self, id: Id, report: &mut Report) {
        let otherwise = self.tree.child(id, "LITERAL_ELSE");
        let then = self.after_condition(id);
        let answers = [then, otherwise.and_then(|otherwise| self.tree.first(otherwise))];
        if answers
            .into_iter()
            .all(|answer| answer.is_some_and(|answer| self.returns_literal(answer)))
        {
            let check = "coding.SimplifyBooleanReturnCheck";
            self.report_token(id, check, "Conditional logic can be removed.", report);
        }
    }

    fn after_condition(&self, id: Id) -> Option<Id> {
        self.tree.next(self.tree.child(id, "RPAREN")?)
    }

    fn returns_literal(&self, id: Id) -> bool {
        let first = match self.tree.kind(id) {
            "SLIST" => self.tree.first(id),
            _ => Some(id),
        };
        first
            .filter(|first| self.tree.kind(*first) == "LITERAL_RETURN")
            .and_then(|first| self.tree.first(first))
            .and_then(|value| self.tree.first(value))
            .is_some_and(|value| self.is_literal(value))
    }

    fn is_literal(&self, id: Id) -> bool {
        LITERALS.contains(&self.tree.kind(id))
    }
}

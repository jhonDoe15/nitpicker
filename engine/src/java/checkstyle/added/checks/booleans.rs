use crate::java::checkstyle::added::module::{Message, Module};
use crate::java::checkstyle::layout::Layout;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const LITERALS: &[&str] = &["LITERAL_TRUE", "LITERAL_FALSE"];
const PARENTHESES: &[&str] = &["LPAREN", "RPAREN"];

const EXPRESSION: Message = Message::new("simplify.expression", "Expression can be simplified.");
const RETURN: Message = Message::new("simplify.boolReturn", "Conditional logic can be removed.");

impl Layout<'_, '_> {
    pub fn boolean_expressions(&self, module: &Module, report: &mut Report) {
        let source = module.source("coding");
        for id in self.tree.ids().filter(|id| self.is_simplifiable(*id)) {
            self.report_from(id, &source, module.message(EXPRESSION, &[]), report);
        }
    }

    /// A boolean literal as an operand, or as the condition or both answers of a `?`.
    fn is_simplifiable(&self, id: Id) -> bool {
        match self.tree.kind(id) {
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
        }
    }

    pub fn boolean_returns(&self, module: &Module, report: &mut Report) {
        let source = module.source("coding");
        let conditions = self.tree.ids().filter(|id| self.tree.kind(*id) == "LITERAL_IF");
        for id in conditions.filter(|id| self.only_picks_a_literal(*id)) {
            self.report_from(id, &source, module.message(RETURN, &[]), report);
        }
    }

    /// Whether both branches of an `if` start by returning a boolean literal.
    fn only_picks_a_literal(&self, id: Id) -> bool {
        let otherwise = self.tree.child(id, "LITERAL_ELSE");
        let then = self.after_condition(id);
        let answers = [then, otherwise.and_then(|otherwise| self.tree.first(otherwise))];
        answers
            .into_iter()
            .all(|answer| answer.is_some_and(|answer| self.returns_literal(answer)))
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

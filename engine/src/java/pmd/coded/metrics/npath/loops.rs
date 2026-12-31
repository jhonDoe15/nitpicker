//! The paths through loops.
use super::Paths;
use super::labels::Leaves;
use super::points::{Decision, State};

/// A loop that tests before its body: what it tests, what runs after each round, and the body.
struct Loop {
    condition: Option<u32>,
    update: Option<u32>,
    body: u32,
}

impl Paths<'_, '_, '_, '_> {
    pub fn any_loop(&mut self, node: u32, mut state: State) -> State {
        let ctx = self.ctx;
        let parts = ctx.kids(node);
        let Some(&body) = parts.last() else {
            return state;
        };
        let (condition, update) = match ctx.name(node) {
            "DoStatement" => return self.do_while(node, state),
            "ForeachStatement" => {
                let iterated = parts.get(1).copied();
                state = self.statements(iterated, state);
                (iterated, None)
            }
            "WhileStatement" => (parts.first().copied(), None),
            _ => {
                state = self.statements(ctx.kid(node, "ForInit"), state);
                let condition = parts.iter().copied().find(|part| ctx.is_expression(*part));
                (condition, ctx.kid(node, "ForUpdate"))
            }
        };
        let round = Loop {
            condition,
            update,
            body,
        };
        self.tested_first(node, state, &round)
    }

    fn tested_first(&mut self, node: u32, state: State, round: &Loop) -> State {
        let ctx = self.ctx;
        let decision = match round.condition {
            Some(condition) => self.condition(condition, state.current),
            None => Decision::none(state.current),
        };
        let mut inside = self.points.fork(&state, decision.holds);
        let labelled = self.enter(node, &mut inside, Leaves::ByBreakOrContinue);
        let end = self.statements([round.body].into_iter().chain(round.update), inside);
        let continued = labelled.continue_point;
        let end = self.exit(labelled, end);
        self.points.connect(continued, end.current);
        let is_true = |test: u32| ctx.is(test, "BooleanLiteral") && ctx.flag(test, "True");
        if ctx.is(node, "ForeachStatement") || !round.condition.is_none_or(is_true) {
            self.points.connect(decision.fails, end.current);
        }
        end
    }

    fn do_while(&mut self, node: u32, mut state: State) -> State {
        let &[body, condition] = self.ctx.kids(node) else {
            return self.statements(self.ctx.kids(node).to_vec(), state);
        };
        let labelled = self.enter(node, &mut state, Leaves::ByBreakOrContinue);
        let mut end = self.statement(body, state);
        self.points.connect(end.current, labelled.continue_point);
        let decision = self.condition(condition, labelled.continue_point);
        end.current = decision.fails;
        let end = self.exit(labelled, end);
        self.points.connect(decision.holds, end.looped);
        end
    }
}

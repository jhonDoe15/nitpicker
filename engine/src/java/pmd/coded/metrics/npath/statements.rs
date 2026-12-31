//! PMD's `CfVisitor`: the paths through statements.
use super::Paths;
use super::labels::Leaves;
use super::points::State;
use crate::java::pmd::coded::metrics::cyclomatic::alternatives;

impl Paths<'_, '_, '_, '_> {
    pub fn statement(&mut self, node: u32, mut state: State) -> State {
        let ctx = self.ctx;
        match ctx.name(node) {
            "ReturnStatement" | "ThrowStatement" | "YieldStatement" | "BreakStatement" | "ContinueStatement" => {
                self.jump(node, state)
            }
            "IfStatement" => self.conditional(node, state),
            "SwitchStatement" => {
                let labelled = self.enter(node, &mut state, Leaves::ByBreak);
                let end = self.switch(node, state);
                self.exit(labelled, end)
            }
            "SwitchExpression" => self.switch_expression(node, state),
            "ForeachStatement" | "WhileStatement" | "ForStatement" | "DoStatement" => self.any_loop(node, state),
            _ if ctx.is_expression(node) => {
                state.current = self.condition(node, state.current).end;
                state
            }
            _ => self.statements(ctx.kids(node).to_vec(), state),
        }
    }

    /// The paths through some nodes, one after the other.
    pub fn statements(&mut self, nodes: impl IntoIterator<Item = u32>, state: State) -> State {
        nodes.into_iter().fold(state, |state, node| self.statement(node, state))
    }

    /// A statement whose paths go on elsewhere, after its expression if it has one.
    fn jump(&mut self, node: u32, state: State) -> State {
        let ctx = self.ctx;
        let state = self.statements(ctx.kids(node).to_vec(), state);
        let to = match ctx.name(node) {
            "ReturnStatement" => Some(state.returned),
            "ThrowStatement" => Some(state.thrown),
            "YieldStatement" => state.yielded,
            "BreakStatement" => state.breaks.of(&ctx.text(node, "Label")),
            _ => state.continues.of(&ctx.text(node, "Label")),
        };
        self.points.leave(&state, to);
        state
    }

    fn conditional(&mut self, node: u32, mut state: State) -> State {
        let ctx = self.ctx;
        let labelled = self.enter(node, &mut state, Leaves::Never);
        let condition = self.condition(ctx.kids(node)[0], state.current);
        let start = self.points.fork(&state, condition.holds);
        let end = self.statements(ctx.nth(node, 1), start);
        let other = match ctx.nth(node, 2) {
            Some(otherwise) => {
                let start = self.points.fork(&state, condition.fails);
                self.statement(otherwise, start).current
            }
            None => condition.fails,
        };
        self.points.connect(other, end.current);
        self.exit(labelled, end)
    }

    /// PMD loses the paths that leave the outer of two switch expressions when the inner one is what the outer tests:
    /// the inner one replaces the place that `yield` goes to. Here each keeps its own.
    fn switch_expression(&mut self, node: u32, mut state: State) -> State {
        let before = state.yielded;
        let yielded = self.points.new(0);
        state.yielded = Some(yielded);
        let mut end = self.switch(node, state);
        self.points.connect(yielded, end.current);
        end.yielded = before;
        end
    }

    fn switch(&mut self, node: u32, state: State) -> State {
        let ctx = self.ctx;
        let Some((&tested, branches)) = ctx.kids(node).split_first() else {
            return state;
        };
        let start = self.statement(tested, state);
        let before = self.points.paths(start.current);
        let none = self.points.new(0);
        let mut falling = self.points.fork(&start, none);
        for &branch in branches {
            let paths = self.points.new(before.wrapping_mul(alternatives(ctx, branch)));
            if ctx.is(branch, "SwitchFallthroughBranch") {
                self.points.connect(paths, falling.current);
                falling = self.branch_body(branch, falling);
                continue;
            }
            let arm = self.points.fork(&start, paths);
            let arm = self.branch_body(branch, arm);
            let is_expression = ctx.is(node, "SwitchExpression");
            let to = if is_expression { arm.yielded } else { arm.breaks.nearest };
            self.points.leave(&arm, to);
        }
        if !self.is_total(node) {
            self.points.connect(start.current, falling.current);
        }
        falling
    }

    fn branch_body(&mut self, branch: u32, state: State) -> State {
        let ctx = self.ctx;
        let parts = ctx.kids(branch).iter().copied();
        self.statements(parts.filter(|part| !ctx.is(*part, "SwitchLabel")), state)
    }

    /// PMD's `JavaAstUtils.isTotalSwitch`.
    fn is_total(&self, switch: u32) -> bool {
        let ctx = self.ctx;
        ctx.is(switch, "SwitchExpression") || ctx.flag(switch, "DefaultCase") || ctx.flag(switch, "Exhaustive")
    }
}

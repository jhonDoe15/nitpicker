//! PMD's `CfExpressionVisitor`: the paths through an expression.
use super::Paths;
use super::points::{Decision, Point};
use crate::java::pmd::coded::ctx::Ctx;
use crate::java::pmd::coded::metrics::cyclomatic::is_boolean_operator;

pub fn decides(ctx: &Ctx, node: u32) -> bool {
    ctx.is(node, "ConditionalExpression") || is_boolean_operator(ctx, node)
}

impl Paths<'_, '_, '_, '_> {
    /// The control flow in a condition, from a copy of the point before it.
    pub fn condition(&mut self, expression: u32, before: Point) -> Decision {
        let start = self.points.copy(before);
        self.expression(expression, start)
    }

    fn expression(&mut self, node: u32, point: Point) -> Decision {
        let ctx = self.ctx;
        if self.decisions[node as usize] == 0 {
            return Decision::none(point);
        }
        match (ctx.name(node), ctx.kids(node)) {
            ("AnonymousClassDeclaration" | "LambdaExpression", _) => Decision::none(point),
            ("ConditionalExpression", &[_, _, _]) => self.ternary(node, point),
            ("UnaryExpression", &[operand]) if ctx.text(node, "Operator") == "!" => {
                self.expression(operand, point).negated()
            }
            ("InfixExpression", &[_, _]) if is_boolean_operator(ctx, node) => self.short_circuit(node, point),
            (_, parts) => {
                let mut point = point;
                for at in 0..parts.len() {
                    point = self.expression(ctx.kids(node)[at], point).end;
                }
                Decision::none(point)
            }
        }
    }

    fn ternary(&mut self, node: u32, point: Point) -> Decision {
        let parts = self.ctx.kids(node);
        let condition = self.condition(parts[0], point);
        let then = self.condition(parts[1], condition.holds);
        let otherwise = self.condition(parts[2], condition.fails);
        Decision {
            end: self.joined(then.end, otherwise.end),
            holds: self.joined(then.holds, otherwise.holds),
            fails: self.joined(then.fails, otherwise.fails),
        }
    }

    fn short_circuit(&mut self, node: u32, point: Point) -> Decision {
        let (parts, is_and) = (self.ctx.kids(node), self.ctx.text(node, "Operator") == "&&");
        let left = self.expression(parts[0], point);
        let right = self.condition(parts[1], if is_and { left.holds } else { left.fails });
        let end = self.joined(left.end, right.end);
        if is_and {
            Decision {
                end,
                holds: right.holds,
                fails: self.points.connect(right.fails, left.fails),
            }
        } else {
            Decision {
                end,
                holds: self.points.connect(right.holds, left.holds),
                fails: right.fails,
            }
        }
    }

    /// A new point with the paths of both.
    fn joined(&mut self, one: Point, other: Point) -> Point {
        let both = self.points.copy(other);
        self.points.connect(one, both)
    }
}

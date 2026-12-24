//! One condition that mixes `&&` and `||` over many operands, so that a reader has to work out which belong
//! together.
mod exempt;

use crate::typescript::ParsedFile;
use crate::typescript::rules::Context;
use crate::typescript::support::each_file::{Check, each_file, has_extension};
use crate::typescript::tree::Tree;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, LogicalOperator, UnaryOperator};
use std::collections::BTreeMap;

const COMMAND: &str = "mixed-condition";
const EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const FEWEST: usize = 5;

#[derive(Default)]
struct Condition<'e, 'a> {
    operands: Vec<&'e Expression<'a>>,
    and: bool,
    or: bool,
}

impl<'e, 'a> Condition<'e, 'a> {
    fn operator(&mut self, operator: LogicalOperator) {
        self.and |= operator == LogicalOperator::And;
        self.or |= operator == LogicalOperator::Or;
    }

    /// An operand is what is left after taking away parentheses, `!`, `&&` and `||`.
    fn read(&mut self, expression: &'e Expression<'a>) {
        match expression {
            Expression::ParenthesizedExpression(wrapper) => self.read(&wrapper.expression),
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => self.read(&unary.argument),
            Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::Coalesce => {
                self.operator(logical.operator);
                self.read(&logical.left);
                self.read(&logical.right);
            }
            // `ready && <List />` renders the element; it checks nothing.
            Expression::JSXElement(_) | Expression::JSXFragment(_) => {}
            _ => self.operands.push(expression),
        }
    }
}

fn joins(kind: AstKind) -> bool {
    matches!(kind, AstKind::LogicalExpression(logical) if logical.operator != LogicalOperator::Coalesce)
}

/// Whether the expression at `index` is part of a longer condition.
fn inside_a_condition(tree: &Tree, index: u32) -> bool {
    std::iter::successors(tree.parent(index), |at| tree.parent(*at))
        .map(|at| tree.kind(at))
        .find(|kind| {
            !matches!(kind, AstKind::ParenthesizedExpression(_))
                && !matches!(kind, AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot)
        })
        .is_some_and(joins)
}

fn message(checks: usize) -> String {
    format!(
        "This condition joins {checks} checks with both `&&` and `||`, so a reader has to work out which belong \
         together. Give each group a name: a `const` or a small function."
    )
}

/// The findings of one file, by where they start.
fn rows(parsed: &ParsedFile) -> BTreeMap<u32, String> {
    let tree = Tree::of(parsed.program);
    let mut rows = BTreeMap::new();
    for index in 0..tree.nodes.len() as u32 {
        let AstKind::LogicalExpression(logical) = tree.kind(index) else { continue };
        if logical.operator == LogicalOperator::Coalesce || inside_a_condition(&tree, index) {
            continue;
        }
        let mut condition = Condition::default();
        condition.operator(logical.operator);
        condition.read(&logical.left);
        condition.read(&logical.right);
        if condition.and
            && condition.or
            && condition.operands.len() >= FEWEST
            && !exempt::is_range_of_one_value(parsed, &condition.operands)
            && !exempt::in_a_list_of_checks(&tree, index)
        {
            rows.insert(logical.span.start, message(condition.operands.len()));
        }
    }
    rows
}

pub fn check(context: &mut Context) {
    for (start, message) in rows(context.file) {
        context.report_at(COMMAND, start, message);
    }
}

pub fn run(args: &[String]) {
    let considered = |relative: &str| has_extension(relative, &EXTENSIONS) && !relative.ends_with(".d.ts");
    let concerned = |text: &str| text.contains("&&") && text.contains("||");
    each_file(COMMAND, args, Check { considered, concerned, found: |parsed| Some(rows(parsed)) });
}

//! What a condition asks for: each of the things that all have to hold for it.
use crate::typescript::overwritten::inputs::{Inputs, Part, Path, named};
use oxc_ast::ast::{Argument, BinaryExpression, BinaryOperator, Expression, LogicalOperator, UnaryOperator};
use oxc_span::GetSpan;

pub enum Kind {
    /// The input is given.
    Has(Path),
    /// The input is missing.
    Lacks(Path),
    Other {
        text: String,
        positive: bool,
        compared: Option<Comparison>,
        reads: Vec<Path>,
    },
}

/// An input and what it is compared with.
pub struct Comparison {
    path: Path,
    /// The one value, unless the comparison is about an order.
    equals: Option<String>,
}

pub struct Term {
    pub kind: Kind,
    /// The input as it is written.
    pub shown: String,
}

impl Term {
    pub fn asked(&self) -> Option<(&str, &Path)> {
        match &self.kind {
            Kind::Has(path) => Some((&self.shown, path)),
            _ => None,
        }
    }

    pub fn same(&self, other: &Term) -> bool {
        match (&self.kind, &other.kind) {
            (Kind::Has(a), Kind::Has(b)) | (Kind::Lacks(a), Kind::Lacks(b)) => a == b,
            (
                Kind::Other {
                    text: a, positive: x, ..
                },
                Kind::Other {
                    text: b, positive: y, ..
                },
            ) => a == b && x == y,
            _ => false,
        }
    }

    /// A condition that is about another input than the one it asks for.
    pub fn mentions(&self, input: &[Part]) -> bool {
        matches!(&self.kind, Kind::Other { reads, .. } if reads.iter().any(|path| path.starts_with(input)))
    }
}

/// One condition asks for what the other says is missing.
pub fn denies(first: &[Term], second: &[Term]) -> bool {
    let against = |a: &[Term], b: &[Term]| {
        a.iter().any(|term| match &term.kind {
            Kind::Lacks(path) => b
                .iter()
                .any(|other| matches!(&other.kind, Kind::Has(asked) if asked == path)),
            _ => false,
        })
    };
    against(first, second) || against(second, first)
}

/// The two compare one input in ways that may not both hold.
pub fn excludes(first: &[Term], second: &[Term]) -> bool {
    let other = |term: &&Term, list: &[Term]| !list.iter().any(|same| same.same(term));
    first.iter().filter(|term| other(term, second)).any(|a| {
        second
            .iter()
            .filter(|term| other(term, first))
            .any(|b| match (&a.kind, &b.kind) {
                (
                    Kind::Other {
                        compared: Some(one),
                        positive,
                        ..
                    },
                    Kind::Other {
                        compared: Some(two),
                        positive: also,
                        ..
                    },
                ) if one.path == two.path => match (&one.equals, &two.equals) {
                    (Some(value), Some(second)) => {
                        (*positive && *also && value != second) || (positive != also && value == second)
                    }
                    _ => true,
                },
                _ => false,
            })
    })
}

impl<'b> Inputs<'_, 'b> {
    fn shown(&self, expression: &Expression<'b>) -> String {
        let text = self.nodes.text(expression.get_inner_expression().span());
        text.replace("?.", ".").replace('!', "")
    }

    /// The input of a path, where the length of a value stands for the value.
    fn input(&self, expression: &Expression<'b>, positive: bool) -> Option<Term> {
        let mut path = self.path(expression)?;
        let mut shown = self.shown(expression);
        if path.len() > 1 && path.last().is_some_and(|last| named(last, "length")) {
            path.pop();
            shown = shown.trim_end_matches(".length").to_string();
        }
        if path.len() == 1 && named(&path[0], "undefined") {
            return None;
        }
        let kind = if positive { Kind::Has(path) } else { Kind::Lacks(path) };
        Some(Term { kind, shown })
    }

    fn other(&self, expression: &Expression<'b>, positive: bool, compared: Option<Comparison>) -> Term {
        let text = self.nodes.text(expression.span()).to_string();
        let reads = self.named_in(expression.span());
        Term {
            kind: Kind::Other {
                text,
                positive,
                compared,
                reads,
            },
            shown: String::new(),
        }
    }

    pub fn terms(&self, condition: &Expression<'b>, positive: bool, into: &mut Vec<Term>) {
        let inner = condition.get_inner_expression();
        match inner {
            Expression::LogicalExpression(both)
                if both.operator
                    == if positive {
                        LogicalOperator::And
                    } else {
                        LogicalOperator::Or
                    } =>
            {
                self.terms(&both.left, positive, into);
                self.terms(&both.right, positive, into);
            }
            Expression::UnaryExpression(not) if not.operator == UnaryOperator::LogicalNot => {
                self.terms(&not.argument, !positive, into);
            }
            Expression::CallExpression(call) => {
                let callee = self.nodes.text(call.callee.span());
                let argument = call.arguments.first().and_then(Argument::as_expression);
                match argument {
                    Some(argument) if callee == "Boolean" => self.terms(argument, positive, into),
                    Some(argument) if callee == "Array.isArray" && positive => self.terms(argument, true, into),
                    _ => into.push(self.other(inner, positive, None)),
                }
            }
            Expression::BinaryExpression(comparison) => {
                let term = self.compared(comparison, positive);
                into.push(term.unwrap_or_else(|| self.other(inner, positive, self.comparison(comparison))));
            }
            _ => into.push(
                self.input(inner, positive)
                    .unwrap_or_else(|| self.other(inner, positive, None)),
            ),
        }
    }

    fn compared(&self, comparison: &BinaryExpression<'b>, positive: bool) -> Option<Term> {
        use BinaryOperator as Op;
        let (left, right) = (&comparison.left, comparison.right.get_inner_expression());
        let operator = comparison.operator;
        let unequal = matches!(operator, Op::Inequality | Op::StrictInequality);
        let equal = matches!(operator, Op::Equality | Op::StrictEquality);
        let written = self.nodes.text(right.span());
        if let Expression::UnaryExpression(of) = left.get_inner_expression()
            && of.operator == UnaryOperator::Typeof
        {
            if written.trim_matches(['\'', '"']) == "undefined" {
                return (equal || unequal).then(|| self.input(&of.argument, positive == unequal))?;
            }
            return (equal && positive).then(|| self.input(&of.argument, true))?;
        }
        if matches!(written, "undefined" | "null") && (equal || unequal) {
            return self.input(left, positive == unequal);
        }
        if matches!(written, "''" | "\"\"") && unequal && positive {
            return self.input(left, true);
        }
        let counted = self.nodes.text(left.span()).ends_with("length");
        let some = (written == "0" && (unequal || operator == Op::GreaterThan))
            || (written == "1" && operator == Op::GreaterEqualThan);
        (counted && some).then(|| self.input(left, positive))?
    }

    fn comparison(&self, comparison: &BinaryExpression<'b>) -> Option<Comparison> {
        use BinaryOperator as Op;
        let value = comparison.right.get_inner_expression();
        let constant = matches!(
            value,
            Expression::StringLiteral(_) | Expression::NumericLiteral(_) | Expression::StaticMemberExpression(_)
        );
        let path = self.path(&comparison.left)?;
        let text = self.nodes.text(value.span()).trim_matches(['\'', '"']).to_string();
        match comparison.operator {
            Op::Equality | Op::StrictEquality if constant => Some(Comparison {
                path,
                equals: Some(text),
            }),
            Op::LessThan | Op::LessEqualThan | Op::GreaterThan | Op::GreaterEqualThan => {
                Some(Comparison { path, equals: None })
            }
            _ => None,
        }
    }
}

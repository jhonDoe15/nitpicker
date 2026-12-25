//! The statement rewrites `simpler-boolean-logic` applies (`shared/logic/rewrites/statements.mts` as
//! `simplify/simpler-rewrites.mts` checks them): an `if` returning two boolean literals, an `if` holding only an
//! `if`, and an `if` with a negated test and an `else`.
use super::simplify::adds_double_negation;
use crate::typescript::rules::logic_terms::{Term, is_boolean_valued, logical, not};

type Range = Option<(u32, u32)>;

/// What a statement rewrite gives at one statement: how many statements it takes and the one it puts there.
struct Replacement {
    count: usize,
    statement: Term,
}

pub fn same_range(left: Range, right: Range) -> bool {
    left.is_some() && left == right
}

fn spanning(first: &Term, last: Option<&Term>) -> Range {
    match (first.range, last.and_then(|last| last.range)) {
        (Some((start, _)), Some((_, end))) => Some((start, end)),
        _ => first.range,
    }
}

fn only_statement(block: Option<&Term>) -> Option<&Term> {
    block
        .filter(|block| block.kind == "block" && block.children.len() == 1)
        .and_then(|block| block.children.first())
}

fn returned_boolean(block: Option<&Term>) -> Option<&str> {
    let statement = if block.is_some_and(|block| block.kind == "return") {
        block
    } else {
        only_statement(block)
    };
    let value = statement
        .filter(|statement| statement.kind == "return")
        .and_then(|statement| statement.children.first());
    value.filter(|value| value.is_boolean_literal()).and_then(Term::value)
}

fn boolean_return(test: &Term, when_true: &str, range: Range) -> Term {
    let value = if when_true == "false" {
        not(test.clone()).placed(range)
    } else if is_boolean_valued(test) {
        test.clone()
    } else {
        not(not(test.clone()).placed(range)).placed(range)
    };
    Term::new("return", None, vec![value]).placed(range)
}

fn is_if(statement: Option<&Term>, length: usize) -> bool {
    statement.is_some_and(|statement| statement.kind == "if" && statement.children.len() == length)
}

fn boolean_returns(statement: &Term, next: Option<&Term>) -> Option<Replacement> {
    let test = statement.children.first().filter(|_| statement.kind == "if")?;
    let alternate = statement.children.get(2);
    let when_true = returned_boolean(statement.children.get(1))?;
    let when_false = returned_boolean(alternate.or(next))?;
    if when_true == when_false {
        return None;
    }
    let count = if alternate.is_none() { 2 } else { 1 };
    let range = if count == 2 {
        spanning(statement, next)
    } else {
        statement.range
    };
    Some(Replacement {
        count,
        statement: boolean_return(test, when_true, range),
    })
}

fn nested_if_merge(statement: &Term) -> Option<Replacement> {
    if !is_if(Some(statement), 2) {
        return None;
    }
    let inner = only_statement(statement.children.get(1)).filter(|inner| is_if(Some(inner), 2))?;
    let (outer_test, (inner_test, inner_consequent)) = (statement.children.first()?, inner.pair()?);
    let test = logical(Some("&&"), vec![outer_test.clone(), inner_test.clone()]).placed(statement.range);
    let merged = Term::new("if", None, vec![left_associated(&test), inner_consequent.clone()]).placed(statement.range);
    Some(Replacement {
        count: 1,
        statement: merged,
    })
}

fn and_operands<'t>(node: &'t Term, found: &mut Vec<&'t Term>) {
    if node.is_logical("&&") {
        node.children.iter().for_each(|child| and_operands(child, found));
    } else {
        found.push(node);
    }
}

/// `mergedTest`: the `&&` operands of the merged test, chained from the left.
fn left_associated(test: &Term) -> Term {
    let mut operands = Vec::new();
    and_operands(test, &mut operands);
    let mut chained = operands.into_iter().cloned();
    let first = chained.next().unwrap_or_else(|| test.clone());
    chained.fold(first, |left, right| {
        logical(Some("&&"), vec![left, right]).placed(test.range)
    })
}

fn negated_branches(statement: &Term) -> Option<Replacement> {
    let [test, consequent, alternate] = statement.children.as_slice() else {
        return None;
    };
    if statement.kind != "if" || !test.is_not() {
        return None;
    }
    let negated = test.children.first()?;
    let swapped = Term::new("if", None, vec![negated.clone(), alternate.clone(), consequent.clone()]);
    Some(Replacement {
        count: 1,
        statement: swapped.placed(statement.range),
    })
}

fn is_else_if(block: Option<&Term>) -> bool {
    let Some(block) = block else { return false };
    let [only] = block.children.as_slice() else {
        return false;
    };
    only.kind == "if" && same_range(block.range, only.range)
}

fn checked(name: &str, statement: &Term, next: Option<&Term>) -> Option<Replacement> {
    match name {
        "boolean-literal-return" => {
            let found = boolean_returns(statement, next)?;
            let consumed: Vec<&Term> = std::iter::once(statement).chain(next).take(found.count).collect();
            (!adds_double_negation(&consumed, &[&found.statement])).then_some(found)
        }
        "nested-if-merge" => nested_if_merge(statement),
        _ => negated_branches(statement).filter(|_| !is_else_if(statement.children.get(2))),
    }
}

pub const STATEMENT_REWRITES: [&str; 3] = ["boolean-literal-return", "nested-if-merge", "negated-condition"];

/// `findRewrite` of one checked rewrite: the block with the first statement it applies to replaced, and the range
/// of the statements it took.
pub fn rewrite_block(name: &str, block: &Term) -> Option<(Term, Range)> {
    for (index, statement) in block.children.iter().enumerate() {
        let Some(found) = checked(name, statement, block.children.get(index + 1)) else {
            continue;
        };
        let range = spanning(statement, block.children.get(index + found.count - 1));
        let mut children = block.children.clone();
        children.splice(index..(index + found.count).min(children.len()), [found.statement]);
        return Some((
            Term {
                children,
                ..block.clone()
            },
            range,
        ));
    }
    None
}

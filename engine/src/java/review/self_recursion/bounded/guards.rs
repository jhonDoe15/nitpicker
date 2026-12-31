//! The conditions that a call depends on: the branches around it, the early exits before it, and the operands and
//! ternaries of its own expression.
use super::counts::{Claim, is_settled_past, split_at};
use crate::java::review::source::{At, Source, Span};

struct Branch {
    test: Span,
    then: Span,
    otherwise: Option<Span>,
}

fn has_head(text: &str) -> bool {
    matches!(text, "if" | "for" | "while")
}

fn starts_kotlin_line(source: &Source, index: At) -> bool {
    source.kotlin && source.starts_line(index) && !matches!(source.text(index), "&&" | "||" | "?:" | "." | "?.")
}

fn simple_end(source: &Source, from: At, to: At) -> At {
    for index in source.top_level(Span::new(from, to)) {
        let text = source.text(index);
        if text == ";" {
            return index + 1;
        }
        if index > from && (text == "else" || starts_kotlin_line(source, index)) {
            return index;
        }
    }
    to
}

/// One past the statement that starts at `from`, the `else` of its `if` included.
fn statement_end(source: &Source, from: At, to: At) -> At {
    let (mut at, mut open) = (from, 0);
    loop {
        let text = source.text(at);
        if has_head(text) && source.text(at + 1) == "(" {
            open += i32::from(text == "if");
            at = source.partner(at + 1).max(at + 1) + 1;
            continue;
        }
        let end = if text == "{" {
            source.partner(at) + 1
        } else {
            simple_end(source, at, to)
        };
        if open == 0 || source.text(end) != "else" {
            return end;
        }
        at = end + 1;
        open -= 1;
    }
}

fn branch_at(source: &Source, index: At, to: At) -> Option<Branch> {
    let open = index + 1;
    if source.text(open) != "(" {
        return None;
    }
    let close = source.partner(open);
    let then = Span::new(close + 1, statement_end(source, close + 1, to));
    let otherwise =
        (source.text(then.to) == "else").then(|| Span::new(then.to + 1, statement_end(source, then.to + 1, to)));
    Some(Branch {
        test: Span::new(open + 1, close),
        then,
        otherwise,
    })
}

fn last_statement(source: &Source, block: Span) -> At {
    if source.text(block.from) != "{" {
        return block.from;
    }
    let end = source.partner(block.from);
    let mut last = block.from + 1;
    loop {
        let next = statement_end(source, last, end);
        if next >= end {
            return last;
        }
        last = next;
    }
}

/// Whether an `if` is itself the branch of another statement, so that leaving it leaves only that one.
fn is_one_of_another(source: &Source, index: At) -> bool {
    let before = source.text(index - 1);
    let labelled = before == ":" && matches!(source.text(index - 3), ";" | "{" | "}");
    let headed = before == ")" && has_head(source.text(source.partner(index - 1) - 1));
    matches!(before, "else" | "do") || labelled || headed
}

fn leaves_for(source: &Source, branch: &Branch, call: At) -> bool {
    let end = branch.otherwise.map_or(branch.then.to, |otherwise| otherwise.to);
    let leaves = matches!(
        source.text(last_statement(source, branch.then)),
        "return" | "throw" | "continue" | "break"
    );
    end <= call
        && leaves
        && !(end..call).any(|index| {
            matches!(source.text(index), "case" | "default" | "->")
                && source.opener(index) == source.opener(branch.then.from)
        })
}

fn branch_claim(source: &Source, body: Span, call: At, index: At) -> Option<Claim> {
    let opener = source.opener(index);
    let outside = opener < body.from;
    let to = if outside { body.to } else { source.partner(opener) };
    if !(outside || (opener < call && source.partner(opener) > call)) {
        return None;
    }
    let branch = branch_at(source, index, to)?;
    let claim = |holds| Claim {
        test: branch.test,
        holds,
    };
    if branch.then.has(call) {
        return Some(claim(false));
    }
    let past = branch.otherwise.is_some_and(|otherwise| otherwise.has(call))
        || (!is_one_of_another(source, index) && leaves_for(source, &branch, call));
    past.then(|| claim(true))
}

/// The open questions of an expression and the ternaries whose `:` stands in it too.
fn questions_in(source: &Source, span: Span) -> (Vec<At>, Vec<Span>) {
    let (mut asked, mut closed) = (Vec::new(), Vec::new());
    if source.kotlin {
        return (asked, closed);
    }
    for index in source.top_level(span) {
        match source.text(index) {
            "?" => asked.push(index),
            ":" => {
                if let Some(question) = asked.pop()
                    && asked.is_empty()
                {
                    closed.push(Span::new(question, index));
                }
            }
            _ => {}
        }
    }
    (asked, closed)
}

fn ternary_claims(source: &Source, span: Span, claims: &mut Vec<Claim>) -> Span {
    let (asked, closed) = questions_in(source, span);
    let mut from = span.from;
    for refused in closed {
        claims.push(Claim {
            test: Span::new(from, refused.from),
            holds: true,
        });
        from = refused.to + 1;
    }
    for question in asked {
        claims.push(Claim {
            test: Span::new(from, question),
            holds: false,
        });
        from = question + 1;
    }
    Span::new(from, span.to)
}

fn starts_expression(text: &str) -> bool {
    matches!(text, ";" | "=" | "," | "return" | "->" | "else" | "{")
}

fn expression_claims(source: &Source, start: At, place: At, claims: &mut Vec<Claim>) {
    let mut from = start;
    for step in source.forward(start).take_while(|step| step.index <= place) {
        if step.index < place && starts_expression(source.text(step.index)) {
            from = step.end;
        } else if starts_kotlin_line(source, step.index) {
            from = step.index;
        }
    }
    let rest = ternary_claims(source, Span::new(from, place), claims);
    let mut either = split_at(source, rest, "||");
    let last = either.pop().unwrap_or(rest);
    let mut both = split_at(source, last, "&&");
    both.pop();
    claims.extend(either.into_iter().map(|test| Claim { test, holds: true }));
    claims.extend(both.into_iter().map(|test| Claim { test, holds: false }));
}

pub fn stops_at_limit(source: &Source, body: Span, call: At, counter: &str) -> bool {
    let mut claims: Vec<Claim> = (body.from..call)
        .filter(|index| source.text(*index) == "if")
        .filter_map(|index| branch_claim(source, body, call, index))
        .collect();
    let mut place = call;
    while place >= body.from {
        let opener = source.opener(place);
        expression_claims(source, (opener + 1).max(body.from), place, &mut claims);
        place = opener;
    }
    claims.into_iter().any(|claim| is_settled_past(source, claim, counter))
}

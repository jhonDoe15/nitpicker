//! When a piece of JSX is on screen: the conditions around it and the returns before it.
use super::states::{Set, States, Writes, truth};
pub use crate::typescript::row_fetches::walk::returns;
use crate::typescript::stale_copy::child::forms::attribute;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone)]
pub struct Condition<'b> {
    text: String,
    holds: bool,
    pub reads: BTreeSet<SymbolId>,
    /// Where the variables it reads are declared: names taken from one value change together.
    from: BTreeSet<NodeId>,
    test: Option<&'b Expression<'b>>,
}

pub struct Shown<'b> {
    pub when: Vec<Condition<'b>>,
    /// Where the outermost `return` around it starts.
    pub returned: Option<u32>,
    /// It is held in a variable, a table or a property on the way, so what shows it is not known.
    pub aside: bool,
}

/// The tag and the key of an element: the same on both sides of a choice make one element.
pub type Signature<'s> = (&'s str, Option<&'s str>);

/// The JSX is a value that something else decides about, not a part of what the component returns.
fn is_kept_aside(above: AstKind) -> bool {
    matches!(
        above,
        AstKind::VariableDeclarator(_)
            | AstKind::AssignmentExpression(_)
            | AstKind::ObjectExpression(_)
            | AstKind::ArrayExpression(_)
            | AstKind::JSXAttribute(_)
            | AstKind::CallExpression(_)
    )
}

impl<'b> Condition<'b> {
    fn of(states: &States<'_, 'b>, text: &str, holds: bool, read: Span, test: Option<&'b Expression<'b>>) -> Self {
        let reads = states.reads(read);
        let scoping = states.nodes.semantic.scoping();
        let variables = reads
            .iter()
            .filter(|symbol| states.nodes.declarator(**symbol).is_some());
        let from = variables.map(|symbol| scoping.symbol_declaration(*symbol)).collect();
        Condition {
            text: text.to_string(),
            holds,
            reads,
            from,
            test,
        }
    }

    fn is_apart(&self, other: &Condition) -> bool {
        self.reads.is_disjoint(&other.reads) && self.from.is_disjoint(&other.from)
    }

    /// Whether the condition lets the element stay after a pick: `picked` is now set to a record.
    pub fn holds_after(&self, states: &States<'_, 'b>, picked: SymbolId, writes: &Writes) -> bool {
        let Some(test) = self.test else {
            return false;
        };
        let written: Vec<SymbolId> = self
            .reads
            .iter()
            .copied()
            .filter(|read| writes.contains_key(read))
            .collect();
        let mut cases: Vec<HashMap<SymbolId, Set>> = vec![HashMap::new()];
        for symbol in written {
            cases = cases
                .iter()
                .flat_map(|case| {
                    writes[&symbol].iter().map(move |set| {
                        let mut case = case.clone();
                        case.insert(symbol, set.clone());
                        case
                    })
                })
                .take(16)
                .collect();
        }
        cases
            .iter()
            .all(|case| truth(states, test, picked, case, 0) == Some(self.holds))
    }
}

/// A condition on the way to the node, and whether it has to hold, unless the other side shows the same element.
fn condition<'b>(
    states: &States<'_, 'b>,
    above: AstKind<'b>,
    span: Span,
    same: Option<Signature>,
) -> Option<(&'b Expression<'b>, bool)> {
    let shows = |other: Span| same.is_some_and(|same| has_same(states, other, same));
    match above {
        AstKind::LogicalExpression(logical) if logical.right.span().contains_inclusive(span) => {
            Some((&logical.left, logical.operator == LogicalOperator::And))
        }
        AstKind::ConditionalExpression(choice) if !choice.test.span().contains_inclusive(span) => {
            let holds = choice.consequent.span().contains_inclusive(span);
            let other = if holds { &choice.alternate } else { &choice.consequent };
            (!shows(other.span())).then_some((&choice.test, holds))
        }
        AstKind::IfStatement(branch) if !branch.test.span().contains_inclusive(span) => {
            let holds = branch.consequent.span().contains_inclusive(span);
            Some((&branch.test, holds))
        }
        _ => None,
    }
}

/// The region renders an element with this tag and key.
fn has_same(states: &States, region: Span, (tag, key): Signature) -> bool {
    states.nodes.within(region).any(|(_, kind)| {
        let AstKind::JSXOpeningElement(element) = kind else {
            return false;
        };
        let written = attribute(element, "key").map(|found| states.nodes.text(found.span));
        states.nodes.text(element.name.span()) == tag && written == key
    })
}

impl<'b> Shown<'b> {
    /// Something that is always on screen.
    pub fn always() -> Shown<'b> {
        Shown {
            when: Vec::new(),
            returned: Some(0),
            aside: false,
        }
    }

    /// What has to hold for a node inside the component's `body` to be rendered.
    pub fn of(
        states: &States<'_, 'b>,
        id: NodeId,
        body: Span,
        statements: &'b [Statement<'b>],
        same: Option<Signature>,
    ) -> Shown<'b> {
        let nodes = states.nodes.semantic.nodes();
        let text = states.nodes.semantic.source_text();
        let span = nodes.kind(id).span();
        let entry = |test: &'b Expression<'b>, holds: bool| {
            Condition::of(states, test.span().source_text(text), holds, test.span(), Some(test))
        };
        let mut shown = Shown {
            when: Vec::new(),
            returned: None,
            aside: false,
        };
        for above in nodes
            .ancestors(id)
            .take_while(|above| body.contains_inclusive(above.kind().span()))
        {
            if let AstKind::ReturnStatement(found) = above.kind() {
                shown.returned = Some(found.span.start);
            }
            shown.aside |= is_kept_aside(above.kind());
            if let AstKind::SwitchCase(case) = above.kind()
                && let AstKind::SwitchStatement(switch) = nodes.parent_kind(above.id())
            {
                let start = case
                    .test
                    .as_ref()
                    .map_or(case.span.start, |test| test.span().start)
                    .to_string();
                shown
                    .when
                    .push(Condition::of(states, &start, true, switch.discriminant.span(), None));
            }
            shown
                .when
                .extend(condition(states, above.kind(), span, same).map(|(test, holds)| entry(test, holds)));
        }
        for statement in statements
            .iter()
            .take_while(|statement| statement.span().end <= span.start)
        {
            if let Statement::IfStatement(branch) = statement
                && returns(&branch.consequent)
                && !same.is_some_and(|same| has_same(states, branch.consequent.span(), same))
            {
                shown.when.push(entry(&branch.test, false));
            }
        }
        shown
    }

    /// Nothing that decides about the one says anything else about the other.
    pub fn is_beside(&self, other: &Shown) -> bool {
        let same = |one: &Condition| {
            other
                .when
                .iter()
                .any(|two| two.holds == one.holds && two.text == one.text)
        };
        let apart = |one: &Condition| other.when.iter().all(|two| one.is_apart(two));
        self.returned.is_some()
            && self.returned == other.returned
            && self.when.iter().all(|one| same(one) || apart(one))
    }
}

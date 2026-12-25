//! `flow/switch.mts`: the arms of a `switch` over a plain variable or member, each with what its entry tells,
//! and the `case` labels the facts before the `switch` decide.
use crate::solver::facts::solve_facts;
use crate::typescript::rules::decided::built::{Built, to_built};
use crate::typescript::rules::decided::facts::{
    Fact, decided, deciding_fact, fact_of_term, reason_or_default, relevant_facts,
};
use crate::typescript::rules::decided::scan::Scan;
use crate::typescript::rules::support::view::{Node, Value};

pub struct Arm<'s> {
    pub statements: Vec<Node<'s>>,
    pub facts: Vec<Fact>,
}

pub struct LabelCheck<'s> {
    pub switch: Node<'s>,
    pub label: Node<'s>,
    pub facts: Vec<Fact>,
}

struct Group<'s> {
    cases: Vec<Node<'s>>,
    falls_in: bool,
}

fn is_jump(node: Node) -> bool {
    matches!(
        node.kind(),
        "ReturnStatement" | "ThrowStatement" | "BreakStatement" | "ContinueStatement"
    )
}

fn is_literal_label(node: Node) -> bool {
    if node.is("UnaryExpression") {
        let negated = node
            .node("argument")
            .is_some_and(|argument| argument.is("Literal") && matches!(argument.get("value"), Value::Number(_)));
        return node.text("operator").as_deref() == Some("-") && negated;
    }
    node.is("Literal") && node.get("regex") == Value::Null
}

fn is_simple_subject(node: Node) -> bool {
    let mut root = node;
    while root.is("MemberExpression") && !root.flag("computed") && !root.flag("optional") {
        let Some(object) = root.node("object") else { break };
        root = object;
    }
    root.is("Identifier") || root.is("ThisExpression")
}

fn ends_in_jump(consequent: &[Node]) -> bool {
    let mut last = consequent.last().copied();
    while let Some(block) = last.filter(|node| node.is("BlockStatement")) {
        match block.nodes("body").last().copied() {
            Some(inner) => last = Some(inner),
            None => break,
        }
    }
    last.is_some_and(is_jump)
}

fn groups_of(cases: Vec<Node>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for case in cases {
        let previous_last = groups.last().and_then(|group| group.cases.last().copied());
        let falls_in = previous_last.is_some_and(|last| !ends_in_jump(&last.nodes("consequent")));
        if let Some(last) = previous_last
            && falls_in
            && last.nodes("consequent").is_empty()
        {
            if let Some(group) = groups.last_mut() {
                group.cases.push(case);
            }
        } else {
            groups.push(Group {
                cases: vec![case],
                falls_in,
            });
        }
    }
    groups
}

fn labels_of<'s>(group: &Group<'s>) -> Vec<Node<'s>> {
    let labels: Vec<Node> = group
        .cases
        .iter()
        .filter_map(|case| case.node("test"))
        .filter(|test| is_literal_label(*test))
        .collect();
    if labels.len() == group.cases.len() {
        labels
    } else {
        Vec::new()
    }
}

impl<'s> Scan<'s, '_> {
    fn equality(&self, subject: Node, label: Node) -> Built {
        Built::new(
            "binary",
            Some("==="),
            vec![to_built(subject, self.file.text), to_built(label, self.file.text)],
        )
    }

    fn excluded(&self, switch: Node, discriminant: Node, label: Node) -> Fact {
        let reason = format!(
            "it is not `case {}` of the `switch` on line {}",
            self.text(label),
            self.line(switch)
        );
        fact_of_term(self.equality(discriminant, label), false, Some(reason))
    }

    fn taking_facts(&self, group: &Group<'s>, switch: Node, discriminant: Node, earlier: &[Node]) -> Vec<Fact> {
        if group.falls_in {
            return Vec::new();
        }
        if group.cases.iter().any(|case| case.node("test").is_none()) {
            return if group.cases.len() > 1 {
                Vec::new()
            } else {
                earlier
                    .iter()
                    .map(|label| self.excluded(switch, discriminant, *label))
                    .collect()
            };
        }
        let labels = labels_of(group);
        let mut equalities = labels.iter().map(|label| self.equality(discriminant, *label));
        let Some(first) = equalities.next() else {
            return Vec::new();
        };
        let joined = equalities.fold(first, |left, right| {
            Built::new("logical", Some("||"), vec![left, right])
        });
        let text: Vec<&str> = labels.iter().map(|label| self.text(*label)).collect();
        let reason = format!(
            "it is in the `case {}` arm of the `switch` on line {}",
            text.join(", "),
            self.line(switch)
        );
        vec![fact_of_term(joined, true, Some(reason))]
    }

    /// `switchFlow`: the arms with what their entry tells, and the label checks; `None` for another subject.
    pub fn switch_flow(&self, switch: Node<'s>, facts: &[Fact]) -> Option<(Vec<Arm<'s>>, Vec<LabelCheck<'s>>)> {
        let discriminant = switch.node("discriminant").filter(|node| is_simple_subject(*node))?;
        let mut arms = Vec::new();
        let mut checks = Vec::new();
        let mut earlier: Vec<Node> = Vec::new();
        for group in groups_of(switch.nodes("cases")) {
            let own = labels_of(&group);
            let before: Vec<Fact> = earlier
                .iter()
                .map(|label| self.excluded(switch, discriminant, *label))
                .collect();
            let mut entry = facts.to_vec();
            entry.extend(self.taking_facts(&group, switch, discriminant, &earlier));
            let last = group
                .cases
                .last()
                .map(|case| case.nodes("consequent"))
                .unwrap_or_default();
            arms.push(Arm {
                statements: last,
                facts: entry,
            });
            for label in &own {
                let mut known = facts.to_vec();
                known.extend(before.iter().cloned());
                checks.push(LabelCheck {
                    switch,
                    label: *label,
                    facts: known,
                });
            }
            earlier.extend(own);
        }
        Some((arms, checks))
    }

    /// `checkLabel`: reports a `case` label the facts before the `switch` decide.
    pub fn check_label(&self, check: &LabelCheck<'s>) {
        let Some(discriminant) = check.switch.node("discriminant") else {
            return;
        };
        let query = self.equality(discriminant, check.label);
        let known = relevant_facts(&check.facts, &fact_of_term(query.clone(), true, None).names);
        if known.is_empty() {
            return;
        }
        let terms: Vec<_> = known.iter().map(|fact| fact.term.clone()).collect();
        let Some(verdict) = decided(solve_facts(&terms, &query.term())) else {
            return;
        };
        let reason = reason_or_default(deciding_fact(&known, &query, verdict).0);
        let condition = format!("{} === {}", self.text(discriminant), self.text(check.label));
        self.report(
            check.label,
            if verdict { "alwaysTrue" } else { "alwaysFalse" },
            &condition,
            &reason,
        );
    }
}

//! `coercions/guard-facts.mts`: what the tests around a coercion tell that still holds when the coercion runs.
use super::chain_operands;
use super::facts::Fact;
use super::flow::sites::{CoercionSite, Guard};
use super::scan::Scan;
use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;

fn run_before(node: Node) -> Vec<Node> {
    let Some(parent) = node.parent() else { return Vec::new() };
    let earlier = if parent.is("ConditionalExpression") {
        parent.node("test").into_iter().collect()
    } else {
        parent.children()
    };
    earlier
        .into_iter()
        .filter(|each| each.end() <= node.start() && !is_function(*each))
        .collect()
}

fn run_between<'s>(branch: Node<'s>, site: Node<'s>) -> Vec<Option<Node<'s>>> {
    let path = std::iter::once(site)
        .chain(site.ancestors())
        .take_while(|node| *node != branch);
    path.flat_map(run_before).map(Some).collect()
}

impl<'s> Scan<'s, '_> {
    fn facts_after(&self, tests: Vec<Node<'s>>, holds: bool) -> Vec<Fact> {
        tests.into_iter().fold(Vec::new(), |mut known, test| {
            known.push(self.fact(
                test,
                holds,
                Some(format!("it is only reached when `{}` is {holds}", self.text(test))),
            ));
            self.after_effects(&known, &self.effects_of(&[Some(test)]))
        })
    }

    fn facts_of_test(&self, guard: &Guard<'s>) -> Vec<Fact> {
        let (test, joins) = (guard.test, if guard.holds { "&&" } else { "||" });
        let whole = self.facts_after(vec![test], guard.holds);
        let is_chain = test.is("LogicalExpression") && test.text("operator").as_deref() == Some(joins);
        if whole.is_empty() && is_chain {
            self.facts_after(chain_operands(test), guard.holds)
        } else {
            whole
        }
    }

    pub fn coercion_guard_facts(&self, site: &CoercionSite<'s>) -> Vec<Fact> {
        let mut found = Vec::new();
        for guard in &site.guards {
            let written = self.effects_of(&[Some(guard.branch)]);
            let mut known = self.facts_of_test(guard);
            known.retain(|each| {
                let is_written = each.names.iter().any(|name| written.writes.contains(name))
                    || (written.member_write && each.reads_members);
                !is_written
            });
            found.extend(self.after_effects(&known, &self.effects_of(&run_between(guard.branch, site.node))));
        }
        found
    }
}

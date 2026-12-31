//! What the arms of a `switch`, `when` or `match` say: an arm runs for its own labels and not for those of the arms
//! before it.
use super::values::is_plain_literal;
use super::{Check, Flow, Run, Scope, Tested, exit_of, statements_of};
use crate::conditions::facts::{Fact, Facts, joined};
use crate::conditions::node::{Node, Tree, binary, each, literal, value_equal, written};
use crate::conditions::reading::types::Types;
use std::collections::HashSet;
use std::rc::Rc;

const VALUE_TYPES: [&str; 12] = [
    "int",
    "long",
    "short",
    "byte",
    "char",
    "String",
    "Integer",
    "Long",
    "Short",
    "Byte",
    "Character",
    "Object",
];

pub fn is_arm(node: &Node) -> bool {
    node.is("statement") && node.value_in(&["case", "rule", "else"])
}

pub fn is_switch(node: &Node) -> bool {
    matches!(node.kind, "statement" | "expression")
        && node.value_in(&["switch", "when", "match"])
        && node
            .children
            .split_first()
            .is_some_and(|(_, arms)| arms.iter().all(|arm| is_arm(arm)))
}

struct Arm<'n> {
    labels: &'n [Tree],
    body: Option<&'n Tree>,
    /// Whether the arm before runs on into this one.
    classic: bool,
    wrapped: bool,
    is_default: bool,
}

fn arm_of(arm: &Tree) -> Arm<'_> {
    let wrapper = arm.children.first().filter(|first| first.is_statement("label"));
    let labels = match (wrapper, arm.children.split_last()) {
        (Some(wrapper), _) => &wrapper.children[..],
        (None, Some((_, labels))) => labels,
        (None, None) => &[],
    };
    let wrapped = wrapper.is_some();
    Arm {
        labels,
        body: arm.children.last(),
        classic: wrapped && arm.value_is("case"),
        wrapped,
        is_default: arm.value_is("else") || (wrapped && labels.is_empty()),
    }
}

/// `Type.CONSTANT` of a label that names a constant of the type.
fn constant_of(label: &Node, of: &str) -> Option<String> {
    if label.is_name("free") {
        return Some(format!("{of}.{}", written(label.text.as_ref())));
    }
    let owner = label.children.first().filter(|_| label.is("member"))?;
    (owner.is("name") && owner.text.as_deref() == Some(of)).then(|| format!("{of}.{}", written(label.value.as_ref())))
}

fn type_of<'t>(subject: &Node, types: &'t Types) -> Option<&'t str> {
    let name = subject.value.as_ref().filter(|_| subject.is("name"))?;
    types.get(name).map(|of| &**of)
}

/// The constants that the unit's switches over a value of their type name.
pub fn enum_constants(tree: &Tree, types: &Types) -> HashSet<String> {
    let mut constants = HashSet::new();
    each(tree, &mut |node| {
        if !is_switch(node) {
            return;
        }
        let Some(of) = type_of(node.first(), types).filter(|of| !VALUE_TYPES.contains(of)) else {
            return;
        };
        for arm in node.children[1..].iter().map(arm_of).filter(|arm| arm.wrapped) {
            constants.extend(arm.labels.iter().filter_map(|label| constant_of(label, of)));
        }
    });
    constants
}

/// The label as a value that a test can compare the subject with.
fn comparable(label: &Tree, subject: &Node, scope: &Scope) -> Option<Tree> {
    if is_plain_literal(label) {
        return Some(label.clone());
    }
    let constant = constant_of(label, type_of(subject, &scope.types)?)?;
    scope.enums.contains(&constant).then(|| {
        Tree::new(Node {
            text: Some(label.text.clone().unwrap_or_else(|| constant.as_str().into())),
            start: label.start,
            ..literal("enum", &constant)
        })
    })
}

/// The labels of an arm as values, or none of them when one is no value.
fn values_of(arm: &Arm, subject: &Node, scope: &Scope) -> Vec<Tree> {
    let values: Option<Vec<Tree>> = arm
        .labels
        .iter()
        .map(|label| comparable(label, subject, scope))
        .collect();
    values.unwrap_or_default()
}

/// Arms that share one body: `case 1: case 2: run();`.
struct Group<'n> {
    arms: Vec<Arm<'n>>,
    /// Whether the body of the group before runs on into this one.
    falls_in: bool,
}

impl<'n> Group<'n> {
    fn body(&self) -> Option<&'n Tree> {
        self.arms.last().and_then(|arm| arm.body)
    }
}

fn groups_of(arms: &[Tree]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group> = Vec::new();
    for arm in arms.iter().map(arm_of) {
        let previous = groups
            .last_mut()
            .filter(|group| arm.classic && exit_of(group.body()).is_none());
        let falls_in = previous.is_some();
        match previous.filter(|group| statements_of(group.body()).is_empty()) {
            Some(group) => group.arms.push(arm),
            None => groups.push(Group {
                arms: vec![arm],
                falls_in,
            }),
        }
    }
    groups
}

struct Switch<'n> {
    node: &'n Tree,
    flow: &'n Flow,
}

impl Switch<'_> {
    fn subject(&self) -> &Tree {
        self.node.first()
    }

    fn named(&self) -> String {
        format!(
            "the `{}` on line {}",
            written(self.node.value.as_ref()),
            self.node.line()
        )
    }

    fn excluding(&self, labels: &[Tree]) -> Vec<Rc<Fact>> {
        let excluded = |label: &Tree| {
            let reason = || format!("it is not `case {}` of {}", label.source(), self.named());
            self.flow.fact(&value_equal(self.subject(), label), false, reason)
        };
        labels.iter().filter_map(excluded).collect()
    }

    /// What running the body of the group says about the subject.
    fn taking(&self, group: &Group, earlier: &[Tree]) -> Vec<Rc<Fact>> {
        if group.falls_in {
            return Vec::new();
        }
        if group.arms.iter().any(|arm| arm.is_default) {
            return match group.arms.len() {
                1 => self.excluding(earlier),
                _ => Vec::new(),
            };
        }
        let mut taken = Vec::new();
        for arm in &group.arms {
            let values = values_of(arm, self.subject(), &self.flow.scope);
            if values.len() != arm.labels.len() {
                return Vec::new();
            }
            taken.extend(values);
        }
        let tests = taken.iter().map(|label| value_equal(self.subject(), label));
        let Some(condition) = tests.reduce(|left, right| Tree::new(binary("||", &left, &right))) else {
            return Vec::new();
        };
        let reason = || {
            let labels: Vec<&str> = taken.iter().map(|label| label.source()).collect();
            format!("it is in the `case {}` arm of {}", labels.join(", "), self.named())
        };
        self.flow.fact(&condition, true, reason).into_iter().collect()
    }
}

#[derive(Default)]
pub struct Arms {
    pub runs: Vec<Run>,
    pub checks: Vec<Check>,
}

fn subject_arms(node: &Tree, facts: &Facts, flow: &Flow) -> Arms {
    let switch = Switch { node, flow };
    let subject = node.first();
    let mut found = Arms::default();
    let mut earlier: Vec<Tree> = Vec::new();
    for group in groups_of(&node.children[1..]) {
        let labelled = group.arms.iter().filter(|arm| !arm.is_default);
        let own: Vec<Tree> = labelled.flat_map(|arm| values_of(arm, subject, &flow.scope)).collect();
        let statements = statements_of(group.body());
        if !statements.is_empty() {
            found.runs.push(Run {
                statements,
                facts: joined(facts, switch.taking(&group, &earlier)),
            });
        }
        if !own.is_empty() {
            let before = joined(facts, switch.excluding(&earlier));
            found.checks.extend(own.iter().map(|label| Check {
                tested: Tested::Condition(value_equal(subject, label)),
                facts: before.clone(),
            }));
        }
        earlier.extend(own);
    }
    found
}

/// The arms of a `when` without a subject: each holds a condition of its own.
fn condition_arms(node: &Tree, facts: &Facts, flow: &Flow) -> Arms {
    let mut found = Arms::default();
    let mut earlier: Vec<Tree> = Vec::new();
    for arm in node.children[1..].iter().map(arm_of) {
        let labels = if arm.is_default { &[] } else { arm.labels };
        let before = earlier.iter().filter_map(|label| {
            let reason = || format!("an earlier arm takes `{}` (line {})", label.source(), label.line());
            flow.fact(label, false, reason)
        });
        let own = labels.iter().filter_map(|label| {
            let reason = || {
                format!(
                    "it is in the `{}` arm of the `when` on line {}",
                    label.source(),
                    node.line()
                )
            };
            flow.fact(label, true, reason)
        });
        found.runs.push(Run {
            statements: statements_of(arm.body),
            facts: joined(facts, before.chain(own)),
        });
        earlier.extend(labels.iter().cloned());
    }
    found
}

/// Whether reading the subject twice gives one value.
pub fn is_simple_subject(subject: &Tree) -> bool {
    matches!(subject.kind, "name" | "this" | "member") && subject.children.iter().all(is_simple_subject)
}

pub fn arm_flow(node: &Tree, facts: &Facts, flow: &Flow) -> Arms {
    let subject = node.first();
    if subject.is("none") {
        return condition_arms(node, facts, flow);
    }
    if is_simple_subject(subject) {
        return subject_arms(node, facts, flow);
    }
    let runs = node.children[1..].iter().map(|arm| Run {
        statements: statements_of(arm.children.last()),
        facts: facts.clone(),
    });
    Arms {
        runs: runs.collect(),
        checks: Vec::new(),
    }
}

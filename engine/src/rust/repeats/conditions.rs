use super::home;
use super::paths::{Operand, Step, operand, operator};
use crate::engine::source::{SourceFile, parent, unparenthesized};
use crate::repeated::{Atom, Home, decided};
use crate::rust::typed::{Held, Values};
use tree_sitter::Node;

const ADVANCING: &[&str] = &[
    "next()",
    "next_back()",
    "pop()",
    "pop_front()",
    "pop_back()",
    "pop_first()",
    "pop_last()",
    "take()",
    "recv()",
    "try_recv()",
];
const JOINED: &[&str] = &["&&", "||"];
const SELF: &str = "self";

pub struct Condition {
    pub subject: String,
    pub atoms: Vec<Atom>,
    pub negated: bool,
    pub home: Option<Home>,
}

pub struct Reader<'r, 'f> {
    pub file: &'f SourceFile,
    pub values: Values<'r, 'f>,
}

fn shared(operands: &[Operand]) -> usize {
    let Some(first) = operands.first() else { return 0 };
    let agrees = |at: usize| {
        operands.iter().all(|other| {
            at + 1 < other.path.steps.len() && other.path.steps[at].written == first.path.steps[at].written
        })
    };
    (0..first.path.steps.len()).take_while(|at| agrees(*at)).count()
}

impl<'f> Reader<'_, 'f> {
    fn chain(&self, node: Node<'f>, joined: &str, out: &mut Vec<Node<'f>>) {
        let node = unparenthesized(node);
        let same = node.kind() == "binary_expression" && operator(self.file, node) == Some(joined);
        match (
            same,
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
        ) {
            (true, Some(left), Some(right)) => {
                self.chain(left, joined, out);
                self.chain(right, joined, out);
            }
            _ => out.push(node),
        }
    }

    fn whole(&self, node: Node<'f>, joined: &str) -> bool {
        let mut outer = parent(node);
        while let Some(held) = outer.filter(|held| held.kind() == "parenthesized_expression") {
            outer = parent(held);
        }
        outer.is_none_or(|held| match held.kind() {
            "let_chain" => false,
            "binary_expression" => operator(self.file, held) != Some(joined),
            _ => true,
        })
    }

    fn unfit(&self, steps: &[Step<'f>]) -> bool {
        steps.windows(2).filter(|pair| pair[1].called).any(|pair| {
            let name = pair[1].written.trim_end_matches("()");
            match self
                .values
                .of(pair[0].node)
                .filter(|held| self.values.project.holds(held))
            {
                Some(Held { id, .. }) => {
                    self.values.project.may_change(&id, name) || self.values.project.unclear(&id, name)
                }
                None => ADVANCING.contains(&pair[1].written.as_str()) || self.values.project.trait_changes(name),
            }
        })
    }

    pub fn condition(&self, node: Node<'f>) -> Option<Condition> {
        if node.kind() != "binary_expression" {
            return None;
        }
        let joined = operator(self.file, node).filter(|held| JOINED.contains(held))?;
        if !self.whole(node, joined) {
            return None;
        }
        let mut parts = Vec::new();
        self.chain(node, joined, &mut parts);
        let read = |part| operand(&self.values, part);
        let operands: Vec<Operand> = parts.into_iter().map(read).collect::<Option<_>>()?;
        let steps = &operands.first()?.path.steps;
        let (at, subject) = (0..shared(&operands)).rev().find_map(|at| {
            let held = self
                .values
                .of(steps[at].node)
                .filter(|held| self.values.project.holds(held))?;
            Some((at, held.id))
        })?;
        if operands.iter().any(|operand| self.unfit(&operand.path.steps)) {
            return None;
        }
        let negated = joined == "&&";
        let member = |steps: &[Step]| {
            steps
                .iter()
                .map(|step| step.written.as_str())
                .collect::<Vec<_>>()
                .join(".")
        };
        let atoms = operands
            .iter()
            .map(|operand| Atom {
                negated: operand.negated,
                member: member(&operand.path.steps[at + 1..]),
                constant: operand.constant.clone(),
            })
            .collect();
        let atoms = decided(atoms, negated)?;
        let own = at == 0 && steps[0].written == SELF;
        let home = own
            .then(|| home::answering(&self.values, node, &subject, negated))
            .flatten();
        Some(Condition {
            subject,
            atoms,
            negated,
            home,
        })
    }
}

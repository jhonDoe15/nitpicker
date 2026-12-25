//! Java decisions written as `if`s or nested conditionals.
use super::super::chain::{Arm, Test, joined, runs};
use super::super::model::{Form, Over, Switch, last, mentions};
use super::{Source, children, declared::over};
use crate::engine::source::Up;
use crate::typescript::lines::LineTable;
use tree_sitter::Node;

fn inner(mut node: Node) -> Node {
    while node.kind() == "parenthesized_expression" {
        let Some(within) = children(node).into_iter().next() else {
            break;
        };
        node = within;
    }
    node
}

/// `OPEN` of `Status.OPEN` or of a constant taken in by name, with the type written before it.
fn constant(source: &Source, node: Node) -> Option<(String, Option<String>)> {
    let shouted =
        |name: &str| name.starts_with(char::is_uppercase) && !name.chars().any(char::is_lowercase) && name.len() > 1;
    let text = source.of(node);
    match node.kind() {
        "identifier" if shouted(text) => Some((text.to_string(), None)),
        "field_access" => {
            let owner = source.of(node.child_by_field_name("object")?);
            let name = source.of(node.child_by_field_name("field")?);
            last(owner)
                .starts_with(char::is_uppercase)
                .then(|| (name.to_string(), Some(owner.to_string())))
        }
        _ => None,
    }
}

struct Compared<'t> {
    test: Test,
    subject: Node<'t>,
}

fn pair<'t>(source: &Source, left: Node<'t>, right: Node<'t>) -> Option<Compared<'t>> {
    let (left, right) = (inner(left), inner(right));
    for (subject, other) in [(left, right), (right, left)] {
        if other.kind() == "null_literal" {
            return Some(Compared {
                test: Test::absent(source.of(subject).to_string()),
                subject,
            });
        }
        if let Some((name, owner)) = constant(source, other).filter(|_| constant(source, subject).is_none()) {
            let test = Test {
                subject: source.of(subject).to_string(),
                named: vec![name],
                owner,
            };
            return Some(Compared { test, subject });
        }
    }
    None
}

fn compared<'t>(source: &Source, condition: Node<'t>) -> Option<Compared<'t>> {
    let node = inner(condition);
    match node.kind() {
        "binary_expression" => {
            let (left, right) = (node.child_by_field_name("left")?, node.child_by_field_name("right")?);
            match source.of(node.child_by_field_name("operator")?) {
                "==" => pair(source, left, right),
                "||" => {
                    let (first, second) = (compared(source, left)?, compared(source, right)?);
                    Some(Compared {
                        test: first.test.or(second.test)?,
                        subject: first.subject,
                    })
                }
                _ => None,
            }
        }
        "method_invocation" if source.of(node.child_by_field_name("name")?) == "equals" => {
            let receiver = node.child_by_field_name("object")?;
            match children(node.child_by_field_name("arguments")?).as_slice() {
                [first, second] if last(source.of(receiver)) == "Objects" => pair(source, *first, *second),
                [only] => pair(source, receiver, *only),
                _ => None,
            }
        }
        "instanceof_expression" => {
            let subject = node.child_by_field_name("left")?;
            let target = node.child_by_field_name("right").or_else(|| {
                let pattern = node.child_by_field_name("pattern")?;
                children(pattern).into_iter().next()
            })?;
            let named = last(source.of(target)).split('<').next()?.to_string();
            let test = Test {
                subject: source.of(subject).to_string(),
                named: vec![named],
                owner: None,
            };
            Some(Compared { test, subject })
        }
        _ => None,
    }
}

/// The last statement of every branch leaves.
fn leaves(node: Node) -> bool {
    match node.kind() {
        "return_statement" | "throw_statement" | "continue_statement" => true,
        "block" => children(node).into_iter().next_back().is_some_and(leaves),
        _ => false,
    }
}

struct Chain<'t> {
    test: Option<Test>,
    subject: Option<Node<'t>>,
    arms: usize,
    leaves: bool,
    otherwise: Option<Node<'t>>,
    conditions: String,
}

fn chain<'t>(source: &Source, first: Node<'t>) -> Chain<'t> {
    let (mut tests, mut subject, mut conditions) = (Vec::new(), None, Vec::new());
    let (mut current, mut all_leave, mut otherwise) = (Some(first), true, None);
    while let Some(node) = current.take() {
        let condition = node.child_by_field_name("condition");
        conditions.extend(condition.map(|condition| source.of(condition)));
        let found = condition.and_then(|condition| compared(source, condition));
        subject = subject.or(found.as_ref().map(|found| found.subject));
        tests.push(found.map(|found| found.test));
        all_leave &= node.child_by_field_name("consequence").is_some_and(leaves);
        match node.child_by_field_name("alternative") {
            Some(next) if next.kind() == "if_statement" => current = Some(next),
            other => otherwise = other,
        }
    }
    let arms = tests.len();
    let leaves = all_leave && otherwise.is_none();
    Chain {
        test: joined(tests),
        subject,
        arms,
        leaves,
        otherwise,
        conditions: conditions.join(" "),
    }
}

fn around(source: &Source, mut node: Node) -> String {
    while let Some(parent) = node.up() {
        node = parent;
        if matches!(
            parent.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression"
        ) {
            break;
        }
    }
    source.of(node).to_string()
}

struct Place<'a, 't> {
    source: &'a Source<'t>,
    lines: &'a LineTable,
}

impl Place<'_, '_> {
    fn found(&self, test: Test, subject: Node, at: Node, form: Form) -> Switch {
        let source = self.source;
        let over = match over(source, subject, 0) {
            Over::Unknown => test.owner.clone().map(Over::Type).unwrap_or_default(),
            known => known,
        };
        Switch {
            form,
            file: source.file.to_string(),
            line: at.start_position().row + 1,
            column: self.lines.column_utf16(source.text, at.start_byte() as u32) as usize + 1,
            over,
            value: test.subject,
            named: test.named,
            around: around(source, at),
            ..Switch::default()
        }
    }
}

/// Whether an `if` or a conditional around the node already looks at the value.
fn narrowed(source: &Source, mut node: Node, subject: &str) -> bool {
    while let Some(parent) = node.up() {
        if matches!(
            parent.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression"
        ) {
            break;
        }
        let condition = parent
            .child_by_field_name("condition")
            .filter(|condition| *condition != node);
        let decides = matches!(parent.kind(), "if_statement" | "ternary_expression");
        if decides && condition.is_some_and(|condition| mentions(source.of(condition), subject)) {
            return true;
        }
        node = parent;
    }
    false
}

fn following(source: &Source, node: Node) -> String {
    node.next_named_sibling()
        .map(|next| source.of(next).to_string())
        .unwrap_or_default()
}

/// The decisions in one list of statements.
fn statements(place: &Place, list: &[Node], found: &mut Vec<Switch>) {
    let source = place.source;
    let chains: Vec<Option<Chain>> = list
        .iter()
        .map(|node| (node.kind() == "if_statement").then(|| chain(source, *node)))
        .collect();
    for (node, chain) in list.iter().zip(&chains) {
        let Some(chain) = chain.as_ref().filter(|chain| !chain.leaves) else {
            continue;
        };
        let (Some(test), Some(subject)) = (chain.test.clone(), chain.subject) else {
            continue;
        };
        let alone = chain.otherwise.is_none() && chain.arms < 2;
        if alone || node.up().is_some_and(|block| narrowed(source, block, &test.subject)) {
            continue;
        }
        let (at, form) = match chain.otherwise {
            Some(otherwise) => (otherwise, Form::LastBranch),
            None => (*node, Form::NoBranch),
        };
        let mut one = place.found(test, subject, at, form);
        one.fallback = chain
            .otherwise
            .map(|otherwise| source.of(otherwise).to_string())
            .unwrap_or_default();
        one.after = following(source, *node);
        found.push(one);
    }
    let arms: Vec<Option<Arm>> = chains
        .iter()
        .map(|chain| {
            chain.as_ref().map(|chain| Arm {
                test: chain.test.clone(),
                leaves: chain.leaves,
                conditions: chain.conditions.clone(),
            })
        })
        .collect();
    for (first, end, test) in runs(&arms) {
        let Some(subject) = chains[first].as_ref().and_then(|chain| chain.subject) else {
            continue;
        };
        if list[first]
            .up()
            .is_some_and(|block| narrowed(source, block, &test.subject))
        {
            continue;
        }
        let (at, form) = match list.get(end) {
            Some(next) => (*next, Form::LastBranch),
            None => (list[first], Form::NoBranch),
        };
        let mut one = place.found(test, subject, at, form);
        let rest = list[end..].iter().map(|node| source.of(*node));
        one.fallback = rest.collect::<Vec<_>>().join(" ");
        found.push(one);
    }
}

fn conditional(place: &Place, node: Node, found: &mut Vec<Switch>) {
    let source = place.source;
    let mut outer = node;
    while let Some(parent) = outer.up().filter(|parent| parent.kind() == "parenthesized_expression") {
        outer = parent;
    }
    let nested = outer.up().is_some_and(|parent| {
        parent.kind() == "ternary_expression" && parent.child_by_field_name("alternative") == Some(outer)
    });
    if nested {
        return;
    }
    let (mut tests, mut subject, mut current) = (Vec::new(), None, node);
    while current.kind() == "ternary_expression" {
        let compared = current
            .child_by_field_name("condition")
            .and_then(|condition| compared(source, condition));
        subject = subject.or(compared.as_ref().map(|compared| compared.subject));
        tests.push(compared.map(|compared| compared.test));
        let Some(next) = current.child_by_field_name("alternative") else {
            return;
        };
        current = inner(next);
    }
    if let (Some(test), Some(subject)) = (joined(tests), subject)
        && !narrowed(source, outer, &test.subject)
    {
        let mut one = place.found(test, subject, current, Form::LastBranch);
        one.fallback = source.of(current).to_string();
        found.push(one);
    }
}

/// The decisions that a node holds itself.
pub fn of(source: &Source, lines: &LineTable, node: Node, found: &mut Vec<Switch>) {
    let place = Place { source, lines };
    match node.kind() {
        "block" | "constructor_body" | "switch_block_statement_group" => statements(&place, &children(node), found),
        "ternary_expression" => conditional(&place, node, found),
        _ => {}
    }
}

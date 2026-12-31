//! `shared/logic/propositional.mts`: decide by trying every row of a truth table, before any number is looked at.
use super::Verdict;
use crate::typescript::rules::logic_terms::purity::is_side_effect_free;
use crate::typescript::rules::logic_terms::{Term, key};
use std::borrow::Borrow;

const MAX_ROWS: usize = 4096;

enum Test {
    Constant(bool),
    Not(Box<Test>),
    Both(Box<Test>, Box<Test>),
    Either(Box<Test>, Box<Test>),
    Choice(Box<Test>, Box<Test>, Box<Test>),
    Atom(usize),
    Chosen { value: usize, literal: usize, equal: bool },
}

#[derive(Default)]
struct Table {
    atoms: Vec<String>,
    choices: Vec<(String, Vec<Option<String>>)>,
    fresh: usize,
}

pub struct LiteralChoice<'a> {
    pub value: &'a Term,
    pub literal: Option<&'a str>,
    pub equal: bool,
}

/// A side-effect-free value compared for strict equality with a literal.
pub fn literal_choice(node: &Term) -> Option<LiteralChoice<'_>> {
    if node.kind != "binary" || !matches!(node.value(), Some("===" | "!==")) {
        return None;
    }
    let (left, right) = node.pair()?;
    let (value, literal) = if left.kind == "literal" {
        (right, left)
    } else {
        (left, right)
    };
    let is_choice = literal.kind == "literal" && value.kind != "literal" && is_side_effect_free(value, false);
    is_choice.then(|| LiteralChoice {
        value,
        literal: literal.value(),
        equal: node.value() == Some("==="),
    })
}

fn position<Item: PartialEq>(items: &mut Vec<Item>, wanted: Item) -> usize {
    items.iter().position(|item| *item == wanted).unwrap_or_else(|| {
        items.push(wanted);
        items.len() - 1
    })
}

impl Table {
    fn atom(&mut self, node: &Term) -> Test {
        let name = if is_side_effect_free(node, false) {
            key(node)
        } else {
            self.fresh += 1;
            format!("occurrence {}", self.fresh)
        };
        Test::Atom(position(&mut self.atoms, name))
    }

    fn chosen(&mut self, choice: &LiteralChoice) -> Test {
        let name = format!("value {}", key(choice.value));
        let value = self
            .choices
            .iter()
            .position(|(known, _)| *known == name)
            .unwrap_or_else(|| {
                self.choices.push((name, Vec::new()));
                self.choices.len() - 1
            });
        let literal = position(&mut self.choices[value].1, choice.literal.map(str::to_string));
        Test::Chosen {
            value,
            literal,
            equal: choice.equal,
        }
    }

    fn compiled(&mut self, node: &Term) -> Option<Test> {
        let mut children = node
            .children
            .iter()
            .map(|child| self.compiled(child).map(Box::new))
            .collect::<Option<Vec<Box<Test>>>>()?
            .into_iter();
        if let Some(choice) = literal_choice(node) {
            return Some(self.chosen(&choice));
        }
        if node.is_boolean_literal() {
            return Some(Test::Constant(node.value() == Some("true")));
        }
        if node.is_not() {
            return Some(Test::Not(children.next()?));
        }
        if node.is_logical("&&") {
            return Some(Test::Both(children.next()?, children.next()?));
        }
        if node.is_logical("||") {
            return Some(Test::Either(children.next()?, children.next()?));
        }
        if node.kind == "conditional" {
            return Some(Test::Choice(children.next()?, children.next()?, children.next()?));
        }
        Some(self.atom(node))
    }

    fn sizes(&self) -> Vec<usize> {
        self.atoms
            .iter()
            .map(|_| 2)
            .chain(self.choices.iter().map(|(_, literals)| literals.len() + 1))
            .collect()
    }
}

struct Row<'a> {
    picks: &'a [usize],
    atoms: usize,
}

impl Test {
    fn holds(&self, row: &Row) -> bool {
        match self {
            Test::Constant(value) => *value,
            Test::Not(operand) => !operand.holds(row),
            Test::Both(left, right) => left.holds(row) && right.holds(row),
            Test::Either(left, right) => left.holds(row) || right.holds(row),
            Test::Choice(test, when_true, when_false) => {
                if test.holds(row) {
                    when_true.holds(row)
                } else {
                    when_false.holds(row)
                }
            }
            Test::Atom(atom) => row.picks[*atom] == 1,
            Test::Chosen { value, literal, equal } => (row.picks[row.atoms + value] == *literal) == *equal,
        }
    }
}

fn picks_of(sizes: &[usize], row: usize) -> Vec<usize> {
    let mut rest = row;
    let mut picks = Vec::with_capacity(sizes.len());
    for size in sizes {
        picks.push(rest % *size);
        rest /= *size;
    }
    picks
}

/// The verdict of the truth table, or nothing when the table would have more than 4,096 rows.
pub fn decide_by_truth_table<Condition: Borrow<Term>>(conditions: &[Condition], query: &Term) -> Option<Verdict> {
    let mut table = Table::default();
    let path = conditions
        .iter()
        .map(|condition| table.compiled(condition.borrow()))
        .collect::<Option<Vec<Test>>>()?;
    let asked = table.compiled(query)?;
    let sizes = table.sizes();
    let rows = sizes.iter().try_fold(1usize, |rows, size| {
        rows.checked_mul(*size).filter(|rows| *rows <= MAX_ROWS)
    })?;
    let (mut can_hold, mut can_fail) = (false, false);
    for row in 0..rows {
        let picks = picks_of(&sizes, row);
        let row = Row {
            picks: &picks,
            atoms: table.atoms.len(),
        };
        if path.iter().all(|condition| condition.holds(&row)) {
            let holds = asked.holds(&row);
            can_hold |= holds;
            can_fail |= !holds;
        }
        if can_hold && can_fail {
            break;
        }
    }
    Some(match (can_hold, can_fail) {
        (false, false) => Verdict::Unreachable,
        (_, false) => Verdict::True,
        (true, true) => Verdict::Open,
        (false, true) => Verdict::False,
    })
}

//! The loops around a call, and whether they can turn many times.
use super::Judge;
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{From, Id, Joint, Kind, Literal, Operator, Turns};
use crate::typescript::unchanged_search::world::calls::{Called, runs_for_each};

/// One loop around a call.
#[derive(Debug, Clone)]
pub struct Turn {
    /// The loop statement, or the callback of a list method.
    pub node: Id,
    /// The parts that run on every turn.
    pub parts: Vec<Id>,
    pub list: Option<Id>,
    /// The list as the message names it.
    pub named: Option<Id>,
    /// The method that runs the callback.
    pub method: Option<String>,
}

impl Judge<'_> {
    /// The loops around a node, from the inside out, up to a function that runs later.
    pub fn turns_around(&self, id: Id) -> Vec<Turn> {
        let code = &self.code;
        let (mut found, mut at) = (Vec::new(), id);
        for above in code.above(id) {
            match code.kind(above) {
                Kind::Loop { turns, body } => {
                    let (head, list) = match turns {
                        Turns::Of { list, .. } => (Some(*list), Some(*list)),
                        Turns::In { object } => (Some(*object), Some(*object)),
                        Turns::Test { start, .. } => (*start, None),
                    };
                    if head != Some(at) {
                        let mut parts = vec![*body];
                        let mut named = list;
                        if let Turns::Test { test, step, .. } = turns {
                            parts.extend(test.iter().chain(step));
                            named = test.filter(|_| step.is_some()).and_then(|test| self.counted(test));
                        }
                        found.push(Turn {
                            node: above,
                            parts,
                            list,
                            named,
                            method: None,
                        });
                    }
                }
                Kind::Function(function) => {
                    let handed = self.world().handed_to(0, *function);
                    let Some((call, place)) = handed.filter(|_| !code.function(*function).waits) else {
                        break;
                    };
                    let Kind::Call { given, .. } = code.kind(call) else {
                        break;
                    };
                    let (list, method) = match self.world().called(0, call) {
                        Called::Method { object, name } if place == 0 && runs_for_each(&name) => (object, name),
                        Called::Global { name, .. } if name == "Array.from" && place == 1 => (given[0].value, name),
                        _ => break,
                    };
                    let turn = Turn {
                        node: above,
                        parts: vec![above],
                        list: Some(list),
                        named: Some(list),
                        method: Some(method),
                    };
                    found.push(turn);
                }
                Kind::Class(_) => break,
                _ => {}
            }
            at = above;
        }
        found
    }

    /// The list whose length a counting loop runs up to.
    fn counted(&self, test: Id) -> Option<Id> {
        let Kind::Binary {
            left,
            right,
            operator: Operator::Less | Operator::More,
        } = self.code.kind(test)
        else {
            return None;
        };
        [*left, *right].into_iter().find_map(|side| match self.code.kind(side) {
            Kind::Member { object, name } if name == "length" => Some(*object),
            _ => None,
        })
    }

    /// Whether the test of a loop ends it after a written number of turns.
    fn ends_soon(&self, test: Id) -> bool {
        match self.code.kind(test) {
            Kind::Literal(_) => true,
            Kind::Logic {
                joint: Joint::And,
                left,
                right,
            } => self.ends_soon(*left) || self.ends_soon(*right),
            Kind::Logic { left, right, .. } => self.ends_soon(*left) && self.ends_soon(*right),
            Kind::Binary {
                left,
                right,
                operator: Operator::Less | Operator::More | Operator::Different,
            } => {
                let bound = |side: Id, other: Id| match self.world().number(0, side) {
                    Some(number) if number.abs() <= 1.0 => self.starts_small(other),
                    Some(_) => true,
                    None => self.world().is_small_number(0, side) && !self.starts_large(other),
                };
                bound(*left, *right) || bound(*right, *left)
            }
            Kind::Unary(inner) => self.ends_soon(*inner),
            Kind::Member { object, name } if name == "length" || name == "size" => self.world().is_few(0, *object),
            _ => false,
        }
    }

    fn counter_start(&self, counter: Id) -> Option<Id> {
        let counter = match self.code.kind(counter) {
            Kind::Step(inner) | Kind::Unary(inner) => *inner,
            _ => counter,
        };
        let Kind::Name(symbol) = self.code.kind(counter) else {
            return None;
        };
        self.code.symbols[*symbol]
            .sources
            .iter()
            .find_map(|source| match source.from {
                From::Value(id) => Some(id),
                _ => None,
            })
    }

    fn starts_small(&self, counter: Id) -> bool {
        if let Kind::Member { object, name } = self.code.kind(counter) {
            return name == "length" && self.world().is_few(0, *object);
        }
        self.counter_start(counter)
            .is_some_and(|start| self.world().is_small_number(0, start))
    }

    fn starts_large(&self, counter: Id) -> bool {
        self.counter_start(counter)
            .is_some_and(|start| !self.world().is_small_number(0, start))
    }

    /// The method runs its callback for the elements of a list, as far as the code shows.
    fn is_list(&self, list: Id) -> bool {
        if matches!(self.code.kind(list), Kind::Call { .. })
            && matches!(self.world().called(0, list), Called::Unread | Called::Parameter(..))
            && !matches!(self.world().type_of(0, list).written, Type::List(_))
        {
            return false;
        }
        let known = |written: &Type| match written {
            Type::List(_) | Type::Tuple(_) | Type::Unknown => true,
            Type::Named(name, _) => name.ends_with("Map"),
            _ => false,
        };
        match &self.world().type_of(0, list).written {
            Type::Union(parts) => parts.iter().any(|part| {
                let part = self.world().settled(0, part);
                known(&part.written) && part.written != Type::Unknown
            }),
            written => known(written),
        }
    }

    pub fn has_many_turns(&self, turn: &Turn) -> bool {
        match self.code.kind(turn.node) {
            Kind::Loop {
                turns: Turns::Of { waits, .. },
                ..
            } if *waits => false,
            Kind::Loop {
                turns: Turns::In { object },
                ..
            } => !self.world().has_few_keys(0, *object),
            Kind::Loop {
                turns: Turns::Test { test, .. },
                ..
            } => match test {
                Some(test)
                    if matches!(
                        self.code.kind(*test),
                        Kind::Literal(Literal::Flag(_) | Literal::Number(_))
                    ) =>
                {
                    false
                }
                Some(test) => !self.ends_soon(*test),
                None => false,
            },
            _ => turn.list.is_some_and(|list| {
                let sized = matches!(self.code.kind(list), Kind::Object(_));
                let is_list = turn.method.is_none() || sized || self.is_list(list);
                is_list && !self.is_short(turn, list) && !self.world().is_few(0, list)
            }),
        }
    }

    /// `Array.from({ length: 4 }, ...)`.
    fn is_short(&self, turn: &Turn, list: Id) -> bool {
        let Kind::Object(entries) = self.code.kind(list) else {
            return false;
        };
        turn.method.as_deref() == Some("Array.from")
            && entries.iter().any(|(_, value)| self.world().is_small_number(0, *value))
    }
}

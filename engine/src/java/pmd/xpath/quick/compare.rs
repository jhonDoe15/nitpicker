use crate::java::pmd::tree::{PmdTree, Value};
use crate::java::pmd::xpath::eval::{Focus, Machine};
use crate::java::pmd::xpath::parse::{Axis, Cmp, Expr, Test};
use crate::java::pmd::xpath::value::{Env, Item, Seq};
use std::borrow::Cow;

fn ordered(cmp: Cmp, left: &str, right: &str) -> bool {
    match cmp {
        Cmp::Eq => left == right,
        Cmp::Ne => left != right,
        Cmp::Lt => left < right,
        Cmp::Le => left <= right,
        Cmp::Gt => left > right,
        Cmp::Ge => left >= right,
    }
}

impl<'a, 't> Machine<'a, 't> {
    fn against(&self, cmp: Cmp, value: &Value, literals: &[Item]) -> Option<bool> {
        let plain = match value {
            Value::Text(text) => {
                return Some(literals.iter().any(|literal| match literal {
                    Item::Text(wanted) => ordered(cmp, text, wanted),
                    other => self.holds(cmp, &Item::Text(text.clone()), other),
                }));
            }
            Value::Flag(flag) => Item::Flag(*flag),
            Value::Whole(whole) => Item::Whole(*whole),
            Value::Real(real) => Item::Real(*real),
            Value::List(_) => return None,
        };
        Some(literals.iter().any(|literal| self.holds(cmp, &plain, literal)))
    }

    fn attribute_against(&self, cmp: Cmp, left: &Expr, right: &Expr, focus: &Focus) -> Option<bool> {
        let (Expr::Step(Axis::Attribute, Test::Named(name), predicates), Some(Item::Node(id))) = (left, focus.item)
        else {
            return None;
        };
        if !predicates.is_empty() || self.seen.borrow().is_some() {
            return None;
        }
        let literal;
        let literals = match right {
            Expr::Fixed(known) => known.0.items(),
            Expr::Text(text) => {
                literal = Item::Text(text.0.clone());
                std::slice::from_ref(&literal)
            }
            Expr::Whole(whole) => {
                literal = Item::Whole(*whole);
                std::slice::from_ref(&literal)
            }
            Expr::Call(call, arguments) if arguments.is_empty() && matches!(call.as_ref(), "true" | "false") => {
                literal = Item::Flag(call.as_ref() == "true");
                std::slice::from_ref(&literal)
            }
            _ => return None,
        };
        let name: &str = name;
        match self.tree.nodes[*id as usize]
            .attributes
            .iter()
            .find(|(key, _)| *key == name)
        {
            Some((_, value)) => self.against(cmp, value, literals),
            None if PmdTree::works_out(name) => None,
            None => Some(false),
        }
    }

    fn atomic<'s>(&self, seq: &'s Seq) -> Cow<'s, [Item]> {
        let plain = |item: &Item| matches!(item, Item::Text(_) | Item::Flag(_) | Item::Whole(_) | Item::Real(_));
        if seq.items().iter().all(plain) {
            Cow::Borrowed(seq.items())
        } else {
            Cow::Owned(self.atoms(seq))
        }
    }

    pub fn general(&self, cmp: Cmp, left: &Expr, right: &Expr, focus: &Focus, env: &mut Env) -> bool {
        if let Some(answer) = self.attribute_against(cmp, left, right, focus) {
            return answer;
        }
        let left = self.eval(left, focus, env);
        if left.is_empty() {
            return false;
        }
        let right = self.eval(right, focus, env);
        let (left, right) = (self.atomic(&left), self.atomic(&right));
        left.iter().any(|a| right.iter().any(|b| self.holds(cmp, a, b)))
    }
}

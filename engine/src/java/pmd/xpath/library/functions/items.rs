//! Functions that call another function for each item.
use super::super::super::value::{Env, Item, Seq};
use super::Call;

impl Call<'_, '_, '_> {
    pub fn on_each_item(&self, env: &mut Env) -> Option<Seq> {
        if self.key() == ("array:get", 2) {
            return Some(match self.first(0) {
                Some(array @ Item::Array(_)) => self.machine.apply(array, vec![self.arguments[1].clone()], env),
                _ => Seq::Empty,
            });
        }
        if !matches!(self.key(), ("fold-left" | "fold-right", 3) | ("for-each" | "filter", 2)) {
            return None;
        }
        let Some(function) = self.first(self.arguments.len() - 1) else {
            return Some(Seq::Empty);
        };
        let items = self.arguments[0].items();
        let mut apply = |given: Vec<Seq>| self.machine.apply(function, given, env);
        let one = |item: &Item| Seq::One(item.clone());
        let mut all = Vec::new();
        match self.name {
            "fold-left" => {
                let start = self.arguments[1].clone();
                return Some(items.iter().fold(start, |total, item| apply(vec![total, one(item)])));
            }
            "fold-right" => {
                let start = self.arguments[1].clone();
                return Some(items.iter().rfold(start, |total, item| apply(vec![one(item), total])));
            }
            "for-each" => {
                for item in items {
                    all.extend(apply(vec![one(item)]).into_vec());
                }
            }
            _ => {
                for item in items {
                    if self.machine.truth(&apply(vec![one(item)])) {
                        all.push(item.clone());
                    }
                }
            }
        }
        Some(Seq::from(all))
    }
}

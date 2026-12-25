use super::super::exprs::{Expr, Id, UNKNOWN};
use super::statements::{Asked, Text};
use super::{Limit, Queries};
use crate::java::bytecode::code::opcodes::{AASTORE, ANEWARRAY};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use std::collections::BTreeMap;
use std::rc::Rc;

const MAKERS: &[&str] = &["createQuery", "createNativeQuery"];
const LONGEST_CHAIN: usize = 60;
const MOST_GROUPS: usize = 1000;

impl Queries<'_> {
    pub fn elements(&self, flow: &Rc<MethodFlow>, call: usize) -> Vec<Id> {
        let Some(member) = flow.call(call) else {
            return Vec::new();
        };
        let place = descriptor::arguments(&member.desc)
            .iter()
            .position(|kind| *kind == "[Ljava/lang/Object;");
        let origins = Origins::new(flow);
        let made = |value| origins.identity(value).terminals.items().to_vec();
        let array = place.map(|place| made(flow.argument(call, place))).unwrap_or_default();
        let [array] = array[..] else { return Vec::new() };
        if !flow.is(array as usize, ANEWARRAY) {
            return Vec::new();
        }
        let mut found = Vec::new();
        for store in (array as usize..call).filter(|index| flow.is(*index, AASTORE)) {
            let of = flow.operands(store);
            if let [into, _, value] = of[..]
                && made(Some(into)) == [array]
            {
                let (at, value) = (self.eval.operands(flow, store)[1], self.eval.value(flow, value));
                let Expr::Int(at) = self.eval.exprs.get(at) else {
                    return Vec::new();
                };
                found.resize(found.len().max(at as usize + 1), UNKNOWN);
                found[at as usize] = value;
            }
        }
        found
    }

    fn query_of(&self, flow: &MethodFlow, call: usize) -> Option<usize> {
        let mut at = call;
        for _ in 0..LONGEST_CHAIN {
            let from = Origins::new(flow).identity(flow.receiver(at)).terminals;
            let [only] = from.items() else { return None };
            at = *only as usize;
            let member = flow.call(at)?;
            if MAKERS.contains(&&*member.name) {
                return Some(at);
            }
            if !member.name.starts_with("set") && &*member.name != "unwrap" {
                return None;
            }
        }
        None
    }

    pub fn set_one_by_one(&self, flow: &Rc<MethodFlow>) -> Vec<Limit> {
        let mut queries: BTreeMap<usize, Vec<(String, Id, usize)>> = BTreeMap::new();
        for index in (0..flow.len()).filter(|index| flow.calls_one_of(*index, &["setParameter"])) {
            let Some(query) = self.query_of(flow, index) else {
                continue;
            };
            let of = self.eval.operands(flow, index);
            let [_, name, value, ..] = of[..] else { continue };
            let name = match self.eval.exprs.get(name) {
                Expr::Text(name) => format!(":{name}"),
                Expr::Int(number) => format!("?{number}"),
                _ => continue,
            };
            queries.entry(query).or_default().push((name, value, index));
        }
        let mut found = Vec::new();
        for (query, given) in queries {
            let of = self.eval.operands(flow, query);
            let Some(Expr::Text(text)) = of.get(1).map(|text| self.eval.exprs.get(*text)) else {
                continue;
            };
            let sql = flow.calls_one_of(query, &["createNativeQuery"]);
            for Asked {
                column,
                bound,
                name,
                group,
            } in self.of_a_text(&Text {
                text: &text,
                sql,
                class: None,
            }) {
                if let Some((_, value, index)) = given.iter().find(|(known, ..)| *known == name) {
                    found.push(Limit {
                        column,
                        bound,
                        value: self.open(&name, *value),
                        index: *index,
                        group: query * MOST_GROUPS + group,
                    });
                }
            }
        }
        found
    }
}

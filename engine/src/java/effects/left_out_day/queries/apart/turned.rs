use super::super::Queries;
use super::held::Held;
use crate::java::bytecode::code::opcodes::ARETURN;
use crate::java::effects::flow::method::MethodFlow;
use rustc_hash::FxHashSet;
use std::rc::Rc;

const TURNS: &[&str] = &["not", "andNot", "orNot"];
const DEEPEST: usize = 4;

impl Queries<'_> {
    pub fn is_turned_round(&self, flow: &Rc<MethodFlow>, index: usize) -> bool {
        self.turned(flow, index, &mut FxHashSet::default(), 0)
    }

    fn turned(&self, flow: &Rc<MethodFlow>, index: usize, seen: &mut FxHashSet<(usize, usize)>, depth: usize) -> bool {
        if depth > DEEPEST || !seen.insert((flow.id, index)) {
            return false;
        }
        let turns: Vec<usize> = (0..flow.len()).filter(|at| flow.calls_one_of(*at, TURNS)).collect();
        if !turns.is_empty() {
            let held = Held::new(flow);
            let holds = |call: &usize| {
                let given = held.arguments(*call);
                let of = if given.is_empty() {
                    flow.receiver(*call).into_iter().collect()
                } else {
                    given
                };
                of.into_iter().any(|value| held.of(value).contains(&index))
            };
            if turns.iter().any(holds) {
                return true;
            }
        }
        let callers = self.eval.callers(flow);
        if callers.is_empty() {
            return false;
        }
        let gives_back = {
            let held = Held::new(flow);
            let ends = (0..flow.len()).filter(|at| flow.is(*at, ARETURN));
            ends.filter_map(|at| flow.top(at))
                .any(|value| held.of(value).contains(&index))
        };
        let used = callers
            .iter()
            .filter(|one| gives_back || one.flow.dynamic(one.index).is_some());
        used.into_iter()
            .any(|one| self.turned(&one.flow, one.index, seen, depth + 1))
    }
}

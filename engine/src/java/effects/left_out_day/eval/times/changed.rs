use super::super::Eval;
use crate::java::bytecode::descriptor::{arguments, returns};
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::{Identity, Origins};
use crate::java::effects::stale::value::slot;
use std::rc::Rc;

const CHANGEABLE: &[&str] = &["Ljava/util/Date;", "Ljava/sql/Timestamp;", "Ljava/sql/Date;"];
const DEEPEST: usize = 3;

fn is_changeable(owner: &str) -> bool {
    CHANGEABLE.iter().any(|kind| kind[1..kind.len() - 1] == *owner)
}

impl Eval<'_> {
    pub(in super::super) fn is_changed_later(&self, flow: &Rc<MethodFlow>, index: usize) -> bool {
        let kind = flow.call(index).map(|call| returns(&call.desc).to_string());
        let made = kind.is_none_or(|kind| CHANGEABLE.contains(&&*kind));
        made && self.changes(flow, &|one| one.terminals.contains(index as u32), 0)
    }

    pub(in super::super) fn changes_parameter(&self, flow: &Rc<MethodFlow>, parameter: u32, depth: usize) -> bool {
        let kinds = arguments(&flow.def().desc);
        let at = (0..kinds.len()).find(|at| flow.parameter_slot(*at) == parameter);
        at.is_some_and(|at| CHANGEABLE.contains(&kinds[at]))
            && self.changes(flow, &|one| one.parameters.contains(parameter), depth)
    }

    fn changes(&self, flow: &Rc<MethodFlow>, is: &dyn Fn(&Identity) -> bool, depth: usize) -> bool {
        let origins = Origins::new(flow);
        (0..flow.len()).any(|at| {
            let Some(member) = flow.call(at) else { return false };
            if is_changeable(&member.owner) {
                return member.name.starts_with("set") && is(&origins.identity(flow.receiver(at)));
            }
            let kinds = arguments(&member.desc);
            let given = |position: &usize| {
                CHANGEABLE.contains(&kinds[*position]) && is(&origins.identity(flow.argument(at, *position)))
            };
            let given: Vec<usize> = (0..kinds.len()).filter(given).collect();
            if given.is_empty() || depth == DEEPEST {
                return false;
            }
            let Some(body) = self.body(flow, at, member) else {
                return false;
            };
            let own = flow.operands(at).len() - kinds.len();
            given
                .iter()
                .any(|position| self.changes_parameter(&body, slot(&body, own + position), depth + 1))
        })
    }
}

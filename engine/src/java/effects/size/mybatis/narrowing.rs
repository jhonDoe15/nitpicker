use super::super::sources::NARROWED;
use super::Sizes;
use crate::java::bytecode::code::opcodes::{ASTORE, INVOKESTATIC, NEW};
use crate::java::bytecode::descriptor;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;

const CRITERIA: &str = "Criteria;";

impl Sizes<'_> {
    pub(super) fn narrows(&self, flow: &MethodFlow, ordered: bool) -> bool {
        (0..flow.len()).any(|at| {
            let Some(call) = flow.call(at) else { return false };
            let name = &*call.name;
            let by_id =
                name == "andIdEqualTo" || (name.starts_with("and") && name.ends_with("In") && !name.ends_with("NotIn"));
            let order = ordered && name == "setOrderByClause";
            let handed = descriptor::arguments(&call.desc)
                .iter()
                .any(|kind| kind.ends_with(CRITERIA));
            by_id
                || handed
                || name == "setDistinct"
                || (order
                    && self
                        .text(flow, flow.argument(at, 0))
                        .is_none_or(|text| NARROWED.is_match(&text)))
        })
    }

    pub(super) fn built_here(&self, flow: &MethodFlow, query: usize, value: Option<Sources<'_>>) -> bool {
        let identity = Origins::new(flow).identity(value);
        let terminals = identity.terminals.items();
        let made = !terminals.is_empty() && terminals.iter().all(|at| flow.is(*at as usize, NEW));
        if !made || !identity.parameters.is_empty() {
            return false;
        }
        let same = |value: Sources<'_>| {
            let held = Origins::new(flow).identity(Some(value)).terminals;
            terminals.iter().any(|at| held.contains(*at))
        };
        (0..flow.len()).filter(|at| *at != query).all(|at| {
            let operands = flow.operands(at);
            let held: Vec<usize> = (0..operands.len())
                .filter(|position| same(operands[*position]))
                .collect();
            let own = flow.call(at).is_some() && !flow.is(at, INVOKESTATIC) && held == [0];
            held.is_empty() || flow.is(at, ASTORE) || own
        })
    }
}

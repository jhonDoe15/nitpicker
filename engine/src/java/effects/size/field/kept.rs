use super::super::across::{Named, key};
use super::super::fill::{Use, holds};
use super::super::{STEPS, Sizes};
use crate::java::bytecode::code::opcodes::{ARETURN, INVOKESTATIC, PUTFIELD};
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use std::collections::HashSet;
use std::rc::Rc;

type Mine<'m> = dyn Fn(Option<Sources<'_>>) -> bool + 'm;

#[derive(Default)]
pub(in super::super) struct Seen {
    fields: HashSet<Named>,
    parameters: HashSet<(usize, usize)>,
    returns: HashSet<usize>,
}

impl Sizes<'_> {
    pub(super) fn kept_field(&self, field: &Named, seen: &mut Seen) -> bool {
        if !seen.fields.insert(field.clone()) {
            return true;
        }
        let loads = self.places().loads.get(field).map_or(&[][..], Vec::as_slice);
        loads
            .iter()
            .all(|(site, get)| self.kept(site, &|value| holds(site, value, *get), seen))
    }

    pub(super) fn kept(&self, flow: &Rc<MethodFlow>, mine: &Mine<'_>, seen: &mut Seen) -> bool {
        self.steps.set(self.steps.get() + 1);
        flow.analyzed()
            && self.steps.get() <= STEPS
            && self.uses(flow, mine).iter().all(|found| match found {
                Use::Read(_) | Use::Added(_) | Use::Constructed(_) => true,
                Use::Captured(at) => self.captured_only_read(flow, *at, mine),
                Use::Leaves(at) => !flow.is(*at, ARETURN) || self.kept_return(flow, seen),
                Use::Other(at) if flow.is(*at, PUTFIELD) => flow.field(*at).is_some_and(|member| {
                    let field = key(member);
                    self.followed(member) && self.kept_field(&field, seen)
                }),
                Use::Other(at) => self.kept_argument(flow, *at, mine, seen),
            })
    }

    fn kept_argument(&self, flow: &Rc<MethodFlow>, at: usize, mine: &Mine<'_>, seen: &mut Seen) -> bool {
        let Some((declaring, method)) = self.target(flow, at) else {
            return false;
        };
        if declaring.method(method).code.is_none() {
            return false;
        }
        let callee = self.program.flow(&declaring, method);
        let skipped = usize::from(!flow.is(at, INVOKESTATIC));
        let operands = flow.operands(at);
        let mut held = (0..operands.len()).filter(|position| mine(Some(operands[*position])));
        held.all(|position| {
            let Some(parameter) = position.checked_sub(skipped) else {
                return false;
            };
            if !seen.parameters.insert((callee.id, parameter)) {
                return true;
            }
            let slot = callee.parameter_slot(parameter);
            let mine = |value: Option<Sources<'_>>| Origins::new(&callee).identity(value).parameters.contains(slot);
            self.kept(&callee, &mine, seen)
        })
    }

    fn kept_return(&self, flow: &Rc<MethodFlow>, seen: &mut Seen) -> bool {
        if !seen.returns.insert(flow.id) {
            return true;
        }
        let def = flow.def();
        let class = &flow.owner.class;
        let member = (class.name.clone(), def.name.clone(), def.desc.clone());
        let places = self.places();
        let sites = places.sites.get(&member).map_or(&[][..], Vec::as_slice);
        self.undispatched(class, def)
            && !places.referred.contains(&member)
            && sites
                .iter()
                .all(|(site, at)| self.kept(site, &|value| holds(site, value, *at), seen))
    }
}

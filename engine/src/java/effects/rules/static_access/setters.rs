//! Whether callers can replace what a static field of the build holds: a non-private method stores its parameter in
//! the field, itself or through the private methods of the class it hands the parameter to.
use super::Access;
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::bytecode::code::opcodes::{INVOKESTATIC, PUTSTATIC};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_PRIVATE;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use std::collections::HashSet;
use std::sync::Arc;

/// A parameter of a method of the class: the method's position and the local the parameter comes in.
type Parameter = (usize, u32);

impl Access<'_> {
    /// Whether a field belongs to the build and no non-private method sets it from its parameter.
    pub(super) fn fixed_field(&self, field: &Member) -> bool {
        if !self.ours(&field.owner) {
            return false;
        }
        let Some(node) = self.program.index.node(&field.owner) else {
            return false;
        };
        let methods = &node.class.methods;
        let mut stored: HashSet<Parameter> = HashSet::new();
        loop {
            let before = stored.len();
            for at in (0..methods.len()).filter(|at| &*methods[*at].name != "<clinit>") {
                let found = self.stored_parameters(node, at, field, &stored);
                if !found.is_empty() && methods[at].access & ACC_PRIVATE == 0 {
                    return false;
                }
                stored.extend(found.into_iter().map(|slot| (at, slot)));
            }
            if stored.len() == before {
                return true;
            }
        }
    }

    /// The parameters of a method that it stores in the field, or hands to a private method known to store them.
    fn stored_parameters(
        &self,
        node: &Arc<Loaded>,
        method: usize,
        field: &Member,
        stored: &HashSet<Parameter>,
    ) -> Vec<u32> {
        let Some(body) = self.program.body(node, method) else {
            return Vec::new();
        };
        let receiver = u32::from(node.class.methods[method].access & ACC_STATIC == 0);
        let given = |value: Option<Sources<'_>>| Origins::new(&body).identity(value).parameters.items().to_vec();
        let mut found = Vec::new();
        for at in 0..body.len() {
            let sets = body.is(at, PUTSTATIC)
                && body
                    .field(at)
                    .is_some_and(|set| set.name == field.name && set.owner == field.owner);
            if sets {
                found.extend(given(body.top(at)));
            } else if !stored.is_empty() {
                self.handed_on(node, &body, at, stored)
                    .into_iter()
                    .for_each(|value| found.extend(given(value)));
            }
        }
        found.retain(|slot| *slot >= receiver);
        found
    }

    /// The arguments of a call that a private method of the class is known to store.
    fn handed_on<'b>(
        &self,
        node: &Arc<Loaded>,
        body: &'b MethodFlow,
        at: usize,
        stored: &HashSet<Parameter>,
    ) -> Vec<Option<Sources<'b>>> {
        let Some(call) = body.call(at).filter(|call| call.owner == node.class.name) else {
            return Vec::new();
        };
        let same = |method: usize| {
            let target = &node.class.methods[method];
            target.name == call.name && target.desc == call.desc
        };
        let slots: Vec<u32> = stored
            .iter()
            .filter(|(method, _)| same(*method))
            .map(|(_, slot)| *slot)
            .collect();
        if slots.is_empty() {
            return Vec::new();
        }
        let mut slot = u32::from(!body.is(at, INVOKESTATIC));
        let mut found = Vec::new();
        for (position, kind) in descriptor::arguments(&call.desc).into_iter().enumerate() {
            if slots.contains(&slot) {
                found.push(body.argument(at, position));
            }
            slot += u32::from(descriptor::size(kind));
        }
        found
    }
}

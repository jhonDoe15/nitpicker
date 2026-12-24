//! The calls the project makes of its own methods.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::effects::classes::index::ACC_INTERFACE;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

const TRANSACTIONAL: &str = "/Transactional;";

/// A call: the method it is in and its node.
pub type Place = (Rc<MethodFlow>, usize);
/// The calls by the name and descriptor of the method they name.
type Calls = HashMap<(Arc<str>, Arc<str>), Vec<Place>>;

pub struct Callers<'a> {
    program: &'a Program,
    calls: OnceCell<Calls>,
}

impl<'a> Callers<'a> {
    pub fn new(program: &'a Program) -> Callers<'a> {
        Callers { program, calls: OnceCell::new() }
    }

    fn calls(&self) -> &Calls {
        self.calls.get_or_init(|| {
            let mut found = Calls::new();
            for flow in self.program.summarised() {
                for at in 0..flow.len() {
                    let Some(call) = flow.call(at) else { continue };
                    if self.program.index.is_project(&call.owner) {
                        let key = (call.name.clone(), call.desc.clone());
                        found.entry(key).or_default().push((flow.clone(), at));
                    }
                }
            }
            found
        })
    }

    /// The calls that can run the method, those it makes of itself left out.
    pub fn of(&self, flow: &MethodFlow) -> impl Iterator<Item = &Place> {
        let index = &self.program.index;
        let (id, owner) = (flow.id, flow.owner_name().to_string());
        let calls = self.calls().get(&(flow.def().name.clone(), flow.def().desc.clone()));
        calls.into_iter().flatten().filter(move |(caller, at)| {
            let related = |named: &str| index.is_subtype(named, &owner) || index.is_subtype(&owner, named);
            caller.id != id && caller.call(*at).is_some_and(|call| related(&call.owner))
        })
    }

    /// Whether only the object itself calls the method, so that no proxy is on the way: no interface declares it and
    /// no annotation hands it to a framework.
    pub fn only_itself(&self, flow: &MethodFlow) -> bool {
        let def = flow.def();
        let handed = |desc: &str| !desc.ends_with(TRANSACTIONAL);
        if def.visible_annotations.iter().any(|one| handed(&one.desc)) {
            return false;
        }
        let itself = |(caller, at): &Place| {
            caller.def().access & ACC_STATIC == 0
                && Origins::new(caller).identity(caller.receiver(*at)).parameters.contains(0)
        };
        let mut callers = self.of(flow).peekable();
        callers.peek().is_some() && callers.all(itself) && !self.promised(flow)
    }

    /// Whether an interface of the class declares the method.
    fn promised(&self, flow: &MethodFlow) -> bool {
        let index = &self.program.index;
        index.ancestors(flow.owner_name()).order.iter().filter_map(|kind| index.library(kind)).any(|header| {
            let named = |class: &crate::java::bytecode::class::ClassFile| {
                let same = |name: &str, desc: &str| *name == *flow.def().name && *desc == *flow.def().desc;
                class.access & ACC_INTERFACE != 0 && class.methods.iter().any(|one| same(&one.name, &one.desc))
            };
            header.class().is_some_and(named)
        })
    }
}

//! The calls the project makes of its own methods.
use crate::java::bytecode::class::ACC_STATIC;
use crate::java::effects::classes::index::ACC_INTERFACE;
use crate::java::effects::flow::functions;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// A reference to a method: the method it is written in and the node that makes it.
type References = HashMap<(Arc<str>, Arc<str>), Vec<Place>>;

const TRANSACTIONAL: &str = "/Transactional;";

/// A call: the method it is in and its node.
pub type Place = (Rc<MethodFlow>, usize);
/// The calls by the name and descriptor of the method they name.
type Calls = HashMap<(Arc<str>, Arc<str>), Vec<Place>>;

pub struct Callers<'a> {
    program: &'a Program,
    calls: OnceCell<Calls>,
    references: OnceCell<References>,
}

impl<'a> Callers<'a> {
    pub fn new(program: &'a Program) -> Callers<'a> {
        Callers {
            program,
            calls: OnceCell::new(),
            references: OnceCell::new(),
        }
    }

    fn calls(&self) -> &Calls {
        self.calls.get_or_init(|| {
            let mut found = Calls::new();
            for flow in self.program.summarised().iter() {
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

    /// The method references that name the method.
    fn references(&self, flow: &MethodFlow) -> Vec<Place> {
        let index = &self.program.index;
        let all = self.references.get_or_init(|| {
            let mut found = References::new();
            for made in self
                .program
                .functions()
                .values()
                .flatten()
                .filter(|made| index.is_project(&made.runs.owner))
            {
                let key = (made.runs.name.clone(), made.runs.desc.clone());
                found
                    .entry(key)
                    .or_default()
                    .push((self.program.flow(&made.class, made.method), made.index));
            }
            found
        });
        let owner = flow.owner_name();
        let named = all
            .get(&(flow.def().name.clone(), flow.def().desc.clone()))
            .into_iter()
            .flatten();
        let related = |named: &str| index.is_subtype(named, owner) || index.is_subtype(owner, named);
        let ours = |place: &&Place| {
            let (maker, at) = place;
            maker
                .dynamic(*at)
                .and_then(|call| functions::made(call))
                .is_some_and(|(_, _, runs)| related(&runs.owner))
        };
        named.filter(ours).cloned().collect()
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
        let this = |caller: &MethodFlow, value| {
            caller.def().access & ACC_STATIC == 0 && Origins::new(caller).identity(value).parameters.contains(0)
        };
        let references = self.references(flow);
        let mut callers = self.of(flow).peekable();
        (callers.peek().is_some() || !references.is_empty())
            && callers.all(|(caller, at)| this(caller, caller.receiver(*at)))
            && references
                .iter()
                .all(|(maker, at)| this(maker, maker.operands(*at).first().copied()))
            && !self.promised(flow)
    }

    /// Whether an interface of the class declares the method.
    fn promised(&self, flow: &MethodFlow) -> bool {
        let index = &self.program.index;
        index
            .ancestors(flow.owner_name())
            .order
            .iter()
            .filter_map(|kind| index.library(kind))
            .any(|header| {
                let named = |class: &crate::java::bytecode::class::ClassFile| {
                    let same = |name: &str, desc: &str| *name == *flow.def().name && *desc == *flow.def().desc;
                    class.access & ACC_INTERFACE != 0 && class.methods.iter().any(|one| same(&one.name, &one.desc))
                };
                header.class().is_some_and(named)
            })
    }
}

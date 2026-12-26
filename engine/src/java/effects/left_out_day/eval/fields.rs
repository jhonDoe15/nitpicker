use super::super::exprs::{Expr, Id, UNKNOWN};
use super::Eval;
use crate::java::bytecode::class::Field;
use crate::java::bytecode::code::opcodes::PUTFIELD;
use crate::java::bytecode::descriptor::object_name;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::MethodFlow;
use rustc_hash::FxHashMap;
use std::rc::Rc;
use std::sync::Arc;

pub type Writes = FxHashMap<(Arc<str>, Arc<str>), Vec<(Rc<MethodFlow>, usize)>>;

impl Eval<'_> {
    pub fn lineage(&self, class: &str) -> Vec<Arc<Loaded>> {
        let mut found = Vec::new();
        let mut next = self.program.index.node(class);
        while let Some(loaded) = next.filter(|_| found.len() < 20) {
            found.push(loaded.clone());
            next = loaded
                .class
                .super_name
                .as_ref()
                .and_then(|name| self.program.index.node(name));
        }
        found
    }

    pub fn field(&self, class: &str, name: &str) -> Option<(Arc<Loaded>, usize)> {
        let place = |loaded: &Arc<Loaded>| loaded.class.fields.iter().position(|field| &*field.name == name);
        self.lineage(class)
            .into_iter()
            .find_map(|loaded| place(&loaded).map(|at| (loaded, at)))
    }

    pub fn ask_field<T>(&self, class: &str, name: &str, ask: impl Fn(&Loaded, &Field) -> T) -> Option<T> {
        self.field(class, name)
            .map(|(loaded, at)| ask(&loaded, &loaded.class.fields[at]))
    }

    pub fn declaring(&self, class: &Arc<str>, name: &str) -> Arc<str> {
        self.field(class, name)
            .map_or_else(|| class.clone(), |(loaded, _)| loaded.class.name.clone())
    }

    pub fn writes(&self, class: &Arc<str>, name: &Arc<str>) -> &[(Rc<MethodFlow>, usize)] {
        let writes = self.writes.get_or_init(|| {
            let mut found = Writes::default();
            for flow in &self.flows {
                for index in (0..flow.len()).filter(|index| flow.is(*index, PUTFIELD)) {
                    let Some(member) = flow.field(index) else { continue };
                    let key = (self.declaring(&member.owner, &member.name), member.name.clone());
                    found.entry(key).or_default().push((flow.clone(), index));
                }
            }
            found
        });
        writes.get(&(class.clone(), name.clone())).map_or(&[], Vec::as_slice)
    }

    pub fn read(&self, of: Id, desc: Option<&str>, name: &str) -> Id {
        let Some(class) = desc.and_then(object_name) else {
            return UNKNOWN;
        };
        let class = self.declaring(&Arc::from(class), name);
        self.named(
            self.exprs.add(Expr::Field {
                of,
                class,
                name: Arc::from(name),
            }),
            name,
        )
    }

    pub fn written(&self, flow: &Rc<MethodFlow>, index: usize) -> Id {
        flow.top(index).map_or(UNKNOWN, |sources| self.value(flow, sources))
    }
}

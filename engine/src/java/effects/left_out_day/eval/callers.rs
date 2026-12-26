use super::super::exprs::Id;
use super::Eval;
use super::calls::slots;
use crate::java::bytecode::class::Method;
use crate::java::bytecode::code::opcodes::{INVOKESPECIAL, INVOKESTATIC};
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::ACC_PUBLIC;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use rustc_hash::FxHashMap;
use std::rc::Rc;

const ENTRIES: &[&str] = &["Mapping;", "/rs/GET;", "/rs/POST;", "/rs/PUT;", "/rs/DELETE;"];

#[derive(Clone)]
pub struct Caller {
    pub flow: Rc<MethodFlow>,
    pub index: usize,
}

pub type Callers = FxHashMap<usize, Vec<Caller>>;

pub fn is_made_by_the_compiler(method: &Method) -> bool {
    &*method.name == "$deserializeLambda$"
}

fn bodies(program: &Program, member: &Member, fixed: bool) -> Vec<Rc<MethodFlow>> {
    let declared = |class: &str| {
        let (owner, method) = program.declaration(class, &member.name, &member.desc)?;
        program.body(&owner, method)
    };
    if program.index.node(&member.owner).is_none() {
        return Vec::new();
    }
    let mut found: Vec<Rc<MethodFlow>> = declared(&member.owner).into_iter().collect();
    if !fixed {
        for class in program.index.implementations(&member.owner) {
            found.extend(declared(&class.class.name).filter(|one| found.iter().all(|other| other.id != one.id)));
        }
    }
    found
}

fn find(program: &Program, flows: &[Rc<MethodFlow>]) -> Callers {
    let mut found = Callers::default();
    let mut add = |member: &Member, fixed: bool, caller: &Caller| {
        for body in bodies(program, member, fixed) {
            found.entry(body.id).or_default().push(caller.clone());
        }
    };
    for flow in flows {
        for index in 0..flow.len() {
            if let Some(member) = flow.call(index) {
                let fixed = flow.is(index, INVOKESTATIC) || flow.is(index, INVOKESPECIAL);
                add(
                    member,
                    fixed,
                    &Caller {
                        flow: flow.clone(),
                        index,
                    },
                );
            }
        }
    }
    let mut functions: Vec<_> = program.functions().values().flatten().collect();
    functions.sort_by_key(|one| (one.class.class.name.clone(), one.method, one.index));
    for function in functions {
        if is_made_by_the_compiler(function.class.method(function.method)) {
            continue;
        }
        let flow = program.flow(&function.class, function.method);
        add(
            &function.runs,
            true,
            &Caller {
                flow,
                index: function.index,
            },
        );
    }
    found
}

impl Eval<'_> {
    pub fn callers(&self, flow: &MethodFlow) -> &[Caller] {
        let callers = self.callers.get_or_init(|| find(self.program, &self.flows));
        callers.get(&flow.id).map_or(&[], Vec::as_slice)
    }

    pub fn given_by(&self, caller: &Caller, body: &MethodFlow) -> FxHashMap<u32, Id> {
        let of = self.operands(&caller.flow, caller.index);
        slots(body, &of)
    }

    pub fn is_entry(&self, flow: &MethodFlow) -> bool {
        flow.def()
            .annotations()
            .any(|one| ENTRIES.iter().any(|end| one.desc.ends_with(end)))
    }

    pub fn may_be_called_from_outside(&self, flow: &MethodFlow) -> bool {
        flow.def().access & ACC_PUBLIC != 0 && !self.is_entry(flow)
    }
}

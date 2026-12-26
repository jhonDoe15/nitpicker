//! The lambdas and method references of a module view, by the name of the interface method they implement.
use super::lambdas::FACTORY;
use super::program::Program;
use crate::java::bytecode::code::{InvokeDynamic, Operand};
use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::{Const, Member};
use crate::java::effects::classes::store::Loaded;
use rustc_hash::FxHashMap;
use std::sync::Arc;

pub struct Function {
    /// The interface the object is made as, and the descriptor of its method.
    pub interface: String,
    pub desc: Arc<str>,
    /// The method the object runs.
    pub runs: Arc<Member>,
    /// Where the object is made: the class, the position of its method and the node.
    pub class: Arc<Loaded>,
    pub method: usize,
    pub index: usize,
}

pub type Functions = FxHashMap<Arc<str>, Vec<Function>>;

/// Classes in name order, methods and instructions in class-file order.
pub(super) fn of(program: &Program) -> Functions {
    let mut found = Functions::default();
    for class in program.index.project_classes() {
        let methods = class.class.methods.iter().enumerate();
        for (method, code) in methods.filter_map(|(at, method)| Some((at, method.code.as_ref()?))) {
            for (index, node) in code.nodes.iter().enumerate() {
                if let Some(Operand::Dynamic(call)) = node.insn().map(|insn| &insn.operand)
                    && let Some((interface, desc, runs)) = made(call)
                {
                    let function = Function {
                        interface,
                        desc,
                        runs,
                        class: class.clone(),
                        method,
                        index,
                    };
                    found.entry(call.name.clone()).or_default().push(function);
                }
            }
        }
    }
    found
}

/// The interface, the descriptor of its method and the method that runs, of an object `LambdaMetafactory` makes.
pub fn made(call: &InvokeDynamic) -> Option<(String, Arc<str>, Arc<Member>)> {
    let interface = descriptor::object_name(descriptor::returns(&call.desc))?.to_string();
    let (Some(Const::MethodType(desc)), Some(Const::Handle(handle))) = (call.arguments.first(), call.arguments.get(1))
    else {
        return None;
    };
    (&*call.bootstrap.member.owner == FACTORY).then(|| (interface, desc.clone(), handle.member.clone()))
}

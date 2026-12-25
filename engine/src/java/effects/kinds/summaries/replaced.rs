//! What a call does when the class it names is never the one that runs: a concrete method of a class that nothing in
//! the view makes is, for a caller, like an abstract one, so the kinds that every concrete subclass reaches count too
//! (#4324). A class counts as made when the view has a `new` of it, a reference to its constructor or its class
//! literal, or when it carries an annotation a framework may make it by. A `super.` call runs the body it names.
use super::{Call, Sum, Summaries};
use crate::java::bytecode::class::{ACC_STATIC, ClassFile};
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{INVOKESPECIAL, NEW};
use crate::java::bytecode::pool::{Const, Handle};
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::index::{ACC_FINAL, ACC_INTERFACE, ACC_PRIVATE, ClassIndex};
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::kinds::imports::Which;
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Replaced {
    made: OnceCell<HashSet<Arc<str>>>,
    /// The classes whose methods run in place of a method, by its key: none when the method itself may run.
    below: RefCell<HashMap<String, Rc<[Arc<str>]>>>,
}

impl Summaries {
    /// The summary of a call's target with the kinds all classes that run in its place share.
    pub(super) fn with_replacing(&self, program: &Program, call: &Call, own: Sum) -> Sum {
        let target = &call.target;
        if self.which != Which::Kinds || call.flow.is(call.index, INVOKESPECIAL) {
            return own;
        }
        let key = program::key(&target.owner, &target.name, &target.desc);
        let known = self.replaced.below.borrow().get(&key).cloned();
        let below = known.unwrap_or_else(|| {
            let found: Rc<[Arc<str>]> = self
                .replaced
                .find(program, &target.owner, &target.name, &target.desc)
                .into();
            self.replaced.below.borrow_mut().insert(key, found.clone());
            found
        });
        let mut sums = below
            .iter()
            .map(|class| self.of(program, class, &target.name, &target.desc));
        let Some(first) = sums.next() else { return own };
        let shared = sums.fold(first, |mut shared, sum| {
            shared.0.retain(|(kind, _)| sum.contains(kind));
            shared
        });
        let mut all = own;
        let fresh: Vec<_> = shared.0.into_iter().filter(|(kind, _)| !all.contains(kind)).collect();
        all.0.extend(fresh);
        all
    }
}

impl Replaced {
    fn find(&self, program: &Program, owner: &str, name: &str, desc: &str) -> Vec<Arc<str>> {
        let index = &program.index;
        let Some(class) = index.node(owner).map(|loaded| &loaded.class) else {
            return Vec::new();
        };
        let Some((declaring, method)) = program.declaration(owner, name, desc) else {
            return Vec::new();
        };
        let method = declaring.method(method);
        let fixed = method.access & (ACC_STATIC | ACC_PRIVATE | ACC_FINAL) != 0 || name.starts_with('<');
        if fixed || program::is_abstract(method) || class.access & (ACC_FINAL | ACC_INTERFACE) != 0 {
            return Vec::new();
        }
        let below: Vec<Arc<str>> = index
            .implementations(owner)
            .iter()
            .map(|class| class.class.name.clone())
            .collect();
        let made =
            || class.annotations().next().is_some() || self.made.get_or_init(|| made(index)).contains(&class.name);
        if !program.replaced(owner, name, desc) || made() {
            Vec::new()
        } else {
            below
        }
    }
}

/// The classes the code of the view makes or names as a class literal.
fn made(index: &ClassIndex) -> HashSet<Arc<str>> {
    let mut found = HashSet::new();
    index
        .project_classes()
        .iter()
        .for_each(|loaded| made_in(&loaded.class, &mut found));
    found
}

fn made_in(class: &ClassFile, found: &mut HashSet<Arc<str>>) {
    let nodes = class
        .methods
        .iter()
        .filter_map(|method| method.code.as_ref())
        .flat_map(|code| &code.nodes);
    for insn in nodes.filter_map(|node| node.insn()) {
        match &insn.operand {
            Operand::Type(name) if insn.opcode == NEW => {
                found.insert(name.clone());
            }
            Operand::Ldc(Const::Class(name)) => {
                found.insert(name.clone());
            }
            Operand::Dynamic(call) => found.extend(call.arguments.iter().filter_map(|argument| match argument {
                Const::Handle(Handle { member, .. }) if &*member.name == "<init>" => Some(member.owner.clone()),
                _ => None,
            })),
            _ => {}
        }
    }
}

//! Whether a start may be made to wait until the commit: a scheduler, a delay, a stage that follows other work, or
//! an executor of the build's own that can hold the work back.
use super::SYNCHRONIZATIONS;
use crate::java::bytecode::annotations::Annotation;
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{INVOKESTATIC, NEW};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::annotations;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use crate::java::effects::kinds::summaries::Call;
use crate::java::effects::starts::Start;
use std::sync::Arc;

const EXECUTOR: &str = "java/util/concurrent/Executor";

/// The names annotations give what they are on.
fn names(given: &[Annotation]) -> impl Iterator<Item = String> {
    let elements = given
        .iter()
        .flat_map(|own| ["value", "name"].map(|element| (own, element)));
    elements.flat_map(|(own, element)| annotations::strings(Some(own), element))
}

/// What the build's own classes run work on.
pub struct Executors<'a> {
    program: &'a Program,
    /// The executors that hold work until the commit.
    waiting: Vec<Arc<Loaded>>,
}

impl<'a> Executors<'a> {
    pub fn new(program: &'a Program) -> Executors<'a> {
        let asks = |flow: &MethodFlow| {
            (0..flow.len()).any(|at| flow.call(at).is_some_and(|call| &*call.owner == SYNCHRONIZATIONS))
        };
        let own = program.index.implementations(EXECUTOR).iter();
        let waiting = own
            .filter(|kind| program.bodies(kind).iter().any(|flow| asks(flow)))
            .cloned()
            .collect();
        Executors { program, waiting }
    }

    pub fn deferred(&self, site: &Call, start: &Start) -> bool {
        let flow = &site.flow;
        let runner = || {
            let given = 1..descriptor::argument_count(&site.target.desc);
            given
                .into_iter()
                .any(|position| self.holds_back(flow, flow.argument(site.index, position)))
        };
        match start.via {
            "scheduler" => true,
            "executor" => {
                self.program.index.is_project(&site.target.owner) || self.holds_back(flow, flow.receiver(site.index))
            }
            "stage" => !flow.is(site.index, INVOKESTATIC) || start.executor.contains("delayedExecutor") || runner(),
            "async" => self.bean(&start.executor),
            _ => false,
        }
    }

    /// Whether the executor is one of the build's own classes, may be one that waits, or runs its work after a delay.
    fn holds_back(&self, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
        let made = |node: &u32| {
            let at = *node as usize;
            if let Some(call) = flow.call(at) {
                return &*call.name == "delayedExecutor" || self.own(object_name(descriptor::returns(&call.desc)));
            }
            match flow.insn(at).map(|insn| &insn.operand) {
                Some(Operand::Field(field)) => self.own(object_name(&field.desc)),
                Some(Operand::Type(class)) if flow.is(at, NEW) => self.own(Some(class)),
                _ => false,
            }
        };
        Origins::new(flow).identity(value).terminals.items().iter().any(made)
    }

    fn own(&self, kind: Option<&str>) -> bool {
        let index = &self.program.index;
        let is = |kind: &str| {
            index.is_subtype(kind, EXECUTOR)
                && (index.is_project(kind) || self.waiting.iter().any(|one| index.is_subtype(&one.class.name, kind)))
        };
        kind.is_some_and(is)
    }

    /// Whether the bean of that name is an executor that waits: its class has the name, or the method that makes it.
    fn bean(&self, name: &str) -> bool {
        if self.waiting.is_empty() {
            return false;
        }
        let mut classes = self.program.index.project_classes().iter();
        classes.any(|node| {
            let simple = node.class.name.rsplit(['/', '$']).next().unwrap_or_default();
            let given = names(&node.class.visible_annotations).any(|given| given == name);
            let waits = self.waiting.iter().any(|one| one.class.name == node.class.name);
            waits && (given || simple.eq_ignore_ascii_case(name)) || self.makes(node, name)
        })
    }

    fn makes(&self, node: &Arc<Loaded>, name: &str) -> bool {
        let named = |flow: &MethodFlow| {
            &*flow.def().name == name || names(&flow.def().visible_annotations).any(|given| given == name)
        };
        let new = |flow: &MethodFlow, at: usize| match flow.insn(at).map(|insn| &insn.operand) {
            Some(Operand::Type(class)) if flow.is(at, NEW) => self.own(Some(class)),
            _ => false,
        };
        self.program
            .bodies(node)
            .iter()
            .any(|flow| named(flow) && (0..flow.len()).any(|at| new(flow, at)))
    }
}

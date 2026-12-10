//! The call sites the rounds of the summaries go over: those of every method with code that the view summarises
//! itself. They do not depend on the classifier, so every summary of a view walks the methods once.
use super::summaries::Call;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_PUBLIC;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::memo::Memo;
use std::rc::Rc;
use std::sync::Arc;

const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";

struct Sites<'a> {
    once: &'a Memo<'a>,
    found: Vec<Call>,
}

impl Visitor for Sites<'_> {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, ctx: Ctx) {
        self.reference(flow, index, call, ctx);
    }

    fn reference(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, _ctx: Ctx) {
        if !self.once.guarded(flow, index) {
            self.found.push(Call { flow: flow.clone(), index, target: target.clone() });
        }
    }

    fn skips(&mut self, flow: &Rc<MethodFlow>, lambda: &Use) -> bool {
        self.once.once(flow, lambda)
    }
}

/// A method Spring runs on another thread: its I/O is not its caller's.
fn detached(flow: &MethodFlow) -> bool {
    let is_async = |annotations: &[crate::java::bytecode::annotations::Annotation]| {
        annotations.iter().any(|annotation| &*annotation.desc == ASYNC)
    };
    let (method, class) = (flow.def(), &flow.owner.class);
    let on_method = is_async(&method.visible_annotations) || is_async(&method.invisible_annotations);
    let on_class = is_async(&class.visible_annotations) || is_async(&class.invisible_annotations);
    on_method || (method.access & ACC_PUBLIC != 0 && on_class)
}

/// Each method with code, by key, and its call sites.
pub type CallSites = Vec<(String, Vec<Call>)>;

/// The call sites in the order the rounds visit them, with the key of the method.
pub fn sites(program: &Program) -> CallSites {
    let walker = Walker::new(program, false);
    let once = Memo::new(program);
    let mut sites = Vec::new();
    for flow in program.summarised() {
        let mut visitor = Sites { once: &once, found: Vec::new() };
        if !detached(&flow) {
            walker.walk(&flow, Ctx::NONE, &mut visitor);
        }
        sites.push((program::key(flow.owner_name(), &flow.def().name, &flow.def().desc), visitor.found));
    }
    sites
}

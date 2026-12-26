//! The call sites the rounds of the summaries go over: those of every method with code that the view summarises
//! itself. They do not depend on the classifier, so every summary of a view walks the methods once. Each site says
//! whether the loop rule spares it (`flow::spared`): only a `catch` reaches it, or it is in a function object kept
//! for later.
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::index::ACC_PUBLIC;
use crate::java::effects::flow::lambdas::Use;
use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::{self, Program};
use crate::java::effects::flow::reach::handled_only;
use crate::java::effects::flow::spared::{deferred, handler_made};
use crate::java::effects::flow::walk::{Ctx, Visitor, Walker};
use crate::java::effects::kinds::targets::Call;
use crate::java::effects::memo::Memo;
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;
use std::sync::Arc;

const ASYNC: &str = "Lorg/springframework/scheduling/annotation/Async;";

struct Sites<'a> {
    program: &'a Program,
    once: &'a Memo<'a>,
    found: Vec<Call>,
    spared: Vec<bool>,
    /// The bodies of function objects kept for later, and the nodes that make one, by flow id.
    later: FxHashSet<usize>,
    made_later: FxHashSet<(usize, usize)>,
    handled: FxHashMap<usize, Vec<bool>>,
}

impl Visitor for Sites<'_> {
    fn visit(&mut self, flow: &Rc<MethodFlow>, index: usize, call: &Arc<Member>, ctx: Ctx) {
        self.reference(flow, index, call, ctx);
    }

    fn reference(&mut self, flow: &Rc<MethodFlow>, index: usize, target: &Arc<Member>, _ctx: Ctx) {
        if !self.once.guarded(flow, index) {
            let handled = self.handled.entry(flow.id).or_insert_with(|| handled_only(flow));
            let only_handled = handled.get(index).copied().unwrap_or(false);
            let later = self.later.contains(&flow.id) || self.made_later.contains(&(flow.id, index));
            self.spared.push(only_handled || later);
            self.found.push(Call {
                flow: flow.clone(),
                index,
                target: target.clone(),
            });
        }
    }

    fn skips(&mut self, flow: &Rc<MethodFlow>, lambda: &Use) -> bool {
        let handled = self.handled.entry(flow.id).or_insert_with(|| handled_only(flow));
        let made_in_handler =
            handled.get(lambda.index).copied().unwrap_or(false) && handler_made(self.program, flow, lambda);
        if made_in_handler || self.later.contains(&flow.id) || deferred(self.program, flow, lambda) {
            self.later.extend(lambda.bodies.iter().map(|body| body.id));
            self.made_later.insert((flow.id, lambda.index));
        }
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

/// Each method with code, by key, its call sites, and whether the loop rule spares each.
pub type CallSites = Vec<(String, Vec<Call>, Vec<bool>)>;

/// The call sites in the order the rounds visit them, with the key of the method.
pub fn sites(program: &Program) -> CallSites {
    let walker = Walker::new(program, false);
    let once = Memo::new(program);
    let mut sites = Vec::new();
    for flow in program.summarised().iter() {
        let (later, made_later, handled) = (FxHashSet::default(), FxHashSet::default(), FxHashMap::default());
        let mut visitor = Sites {
            program,
            once: &once,
            found: Vec::new(),
            spared: Vec::new(),
            later,
            made_later,
            handled,
        };
        if !detached(flow) {
            walker.walk(flow, Ctx::NONE, &mut visitor);
        }
        let key = program::key(flow.owner_name(), &flow.def().name, &flow.def().desc);
        sites.push((key, visitor.found, visitor.spared));
    }
    sites
}

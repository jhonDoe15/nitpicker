use crate::java::effects::flow::method::MethodFlow;
use crate::java::effects::flow::program::Program;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const PAGERS: &[&str] = &[
    "com/github/pagehelper/PageHelper",
    "com/github/pagehelper/page/PageMethod",
];
const STARTS: &[&str] = &["startPage", "offsetPage"];
const AROUND: &[&str] = &[
    "org/springframework/web/servlet/HandlerInterceptor",
    "javax/servlet/Filter",
    "jakarta/servlet/Filter",
];
const ASPECT: &str = "Lorg/aspectj/lang/annotation/Aspect;";
const ENTRIES: &[&str] = &[
    "Mapping;",
    "/Scheduled;",
    "/EventListener;",
    "/KafkaListener;",
    "/RabbitListener;",
    "/RabbitHandler;",
];

#[derive(Default)]
pub(super) struct Paging {
    everywhere: bool,
    paged: HashSet<usize>,
    callers: HashMap<usize, Vec<usize>>,
    entries: HashSet<usize>,
    used: bool,
}

fn closure(from: impl IntoIterator<Item = usize>, edges: &HashMap<usize, Vec<usize>>) -> HashSet<usize> {
    let mut queue: Vec<usize> = from.into_iter().collect();
    let mut seen: HashSet<usize> = queue.iter().copied().collect();
    while let Some(next) = queue.pop() {
        queue.extend(
            edges
                .get(&next)
                .into_iter()
                .flatten()
                .filter(|found| seen.insert(**found)),
        );
    }
    seen
}

impl Paging {
    pub(super) fn open(&self, flow: &MethodFlow) -> bool {
        if !self.used {
            return true;
        }
        if self.everywhere || self.paged.contains(&flow.id) {
            return false;
        }
        let above = closure([flow.id], &self.callers);
        let roots: Vec<&usize> = above.iter().filter(|id| !self.callers.contains_key(id)).collect();
        !roots.is_empty() && roots.iter().all(|id| self.entries.contains(id))
    }

    pub(super) fn of(program: &Program) -> Paging {
        let used = PAGERS.iter().any(|pager| program.index.library(pager).is_some());
        let mut found = Paging { used, ..Paging::default() };
        if !found.used {
            return found;
        }
        let mut callees: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut seeds = Vec::new();
        for flow in program.all() {
            if entry(&flow) {
                found.entries.insert(flow.id);
            }
            for target in found.edges(program, &flow, &mut seeds) {
                callees.entry(flow.id).or_default().push(target);
                found.callers.entry(target).or_default().push(flow.id);
            }
        }
        let starting = closure(seeds, &found.callers);
        found.paged = closure(starting, &callees);
        found
    }

    fn edges(&mut self, program: &Program, flow: &Rc<MethodFlow>, seeds: &mut Vec<usize>) -> Vec<usize> {
        let mut targets = Vec::new();
        for lambda in program.lambdas(flow).iter() {
            targets.extend(lambda.bodies.iter().map(|body| body.id));
        }
        for at in 0..flow.len() {
            let Some(call) = flow.call(at) else { continue };
            if PAGERS.contains(&&*call.owner) && STARTS.contains(&&*call.name) {
                seeds.push(flow.id);
                let owner = flow.owner_name();
                let around = AROUND.iter().any(|kind| program.index.is_subtype(owner, kind));
                self.everywhere |= around || program.index.annotated(owner, ASPECT);
            }
            let own = program.index.node(&call.owner).into_iter();
            let below = program.index.implementations(&call.owner);
            for node in own.chain(below) {
                let declared = program.declaration(&node.class.name, &call.name, &call.desc);
                let body = declared.filter(|(node, method)| node.method(*method).code.is_some());
                targets.extend(body.map(|(node, method)| program.flow(&node, method).id));
            }
        }
        targets
    }
}

fn entry(flow: &MethodFlow) -> bool {
    let def = flow.def();
    let annotated = def
        .visible_annotations
        .iter()
        .any(|annotation| ENTRIES.iter().any(|end| annotation.desc.ends_with(end)));
    annotated || (&*def.name == "main" && &*def.desc == "([Ljava/lang/String;)V")
}

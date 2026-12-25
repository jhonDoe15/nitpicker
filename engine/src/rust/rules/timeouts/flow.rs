use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, calls, holder_value, receiver};
use std::collections::{HashMap, HashSet};

pub const BODIES: &[&str] = &["closure_expression", "async_block"];
const HOLDS: &[&str] = &["Ok", "Some", "Arc::new", "Rc::new", "Box::new", "Box::pin"];
const ADDS: &[&str] = &["spawn", "push", "push_back", "extend"];

#[derive(Default)]
pub struct Values {
    reads: HashMap<u32, Vec<u32>>,
    given: HashMap<u32, Vec<u32>>,
    taken: HashMap<u32, Vec<u32>>,
    added: HashMap<u32, Vec<u32>>,
}

impl Values {
    pub fn of(view: &View, bindings: &Bindings) -> Values {
        let mut values = Values::default();
        for binding in bindings.all() {
            if let Some(value) = holder_value(view, binding.holder) {
                values.take(binding.node, value);
            }
        }
        for node in view.all() {
            match view.kind(node) {
                "identifier" => {
                    if let Some(binding) = bindings.resolve(node) {
                        values.reads.entry(binding.node).or_default().push(node);
                    }
                }
                "assignment_expression" => {
                    let target = view.field(node, "left").and_then(|left| bindings.resolve(left));
                    if let Some((target, value)) = target.zip(view.field(node, "right")) {
                        values.take(target.node, value);
                    }
                }
                "call_expression" if callee(view, node).is_some_and(|name| ADDS.contains(&name)) => {
                    if let Some(on) = receiver(view, node).and_then(|on| bindings.resolve(on)) {
                        values.added.entry(on.node).or_default().extend(arguments(view, node));
                    }
                }
                _ => {}
            }
        }
        values
    }

    fn take(&mut self, binding: u32, value: u32) {
        self.given.entry(value).or_default().push(binding);
        self.taken.entry(binding).or_default().push(value);
    }

    pub fn taken(&self, binding: u32) -> &[u32] {
        self.taken.get(&binding).map_or(&[], Vec::as_slice)
    }
}

pub struct Flow<'v, 'f> {
    view: &'v View<'f>,
    pub scope: u32,
    pub site: u32,
    names: HashSet<u32>,
    own: HashSet<u32>,
}

fn still_it(view: &View, node: u32) -> bool {
    let head = || view.parent(node).and_then(|call| view.field(call, "function")).map_or("", |head| view.text(head));
    let given = view.kind(node) == "arguments" && !HOLDS.iter().any(|name| head().ends_with(name));
    !given && !BODIES.contains(&view.kind(node))
}

impl<'v, 'f> Flow<'v, 'f> {
    pub fn of(view: &'v View<'f>, values: &Values, (scope, site): (u32, u32), ends: &[&str]) -> Flow<'v, 'f> {
        let mut flow = Flow { view, scope, site, names: HashSet::from([site]), own: HashSet::new() };
        let mut open = vec![site];
        while let Some(name) = open.pop() {
            let (mut at, mut waits) = (name, true);
            loop {
                flow.own.insert(at);
                for binding in values.given.get(&at).into_iter().flatten().filter(|_| waits) {
                    let used = values.reads.get(binding).into_iter().flatten();
                    open.extend(used.filter(|used| flow.names.insert(**used)));
                }
                let Some(outer) = view.parent(at).filter(|outer| at != scope && still_it(view, *outer)) else { break };
                let ended =
                    view.kind(outer) == "call_expression" && callee(view, outer).is_some_and(|by| ends.contains(&by));
                waits = waits && !ended && view.kind(outer) != "await_expression";
                at = outer;
            }
        }
        flow
    }

    pub fn called_on(&self, names: &[&str]) -> Option<u32> {
        calls(self.view, self.scope).into_iter().find(|call| {
            callee(self.view, *call).is_some_and(|name| names.contains(&name))
                && receiver(self.view, *call).is_some_and(|on| self.own.contains(&on))
        })
    }

    pub fn passed_on(&self) -> bool {
        calls(self.view, self.scope).into_iter().flat_map(|call| arguments(self.view, call)).any(|given| {
            let inner = match self.view.kind(given) {
                "reference_expression" if self.view.text(given).starts_with("&mut ") => {
                    self.view.field(given, "value").unwrap_or(given)
                }
                _ => given,
            };
            self.names.contains(&inner)
        })
    }
}

pub struct Covered<'l, 'v, 'f> {
    view: &'v View<'f>,
    bindings: &'l Bindings,
    values: &'l Values,
    seen: HashSet<(u32, bool)>,
    open: Vec<(u32, bool)>,
    names: HashSet<u32>,
    pub nodes: HashSet<u32>,
}

impl<'l, 'v, 'f> Covered<'l, 'v, 'f> {
    pub fn of(view: &'v View<'f>, bindings: &'l Bindings, values: &'l Values, regions: Vec<u32>) -> HashSet<u32> {
        let open = regions.into_iter().map(|region| (region, false)).collect();
        let (seen, names, nodes) = (HashSet::new(), HashSet::new(), HashSet::new());
        let mut covered = Covered { view, bindings, values, seen, open, names, nodes };
        while let Some((node, inside)) = covered.open.pop() {
            covered.visit(node, inside);
        }
        covered.nodes
    }

    fn visit(&mut self, node: u32, inside: bool) {
        let kind = self.view.kind(node);
        let awaited = kind == "await_expression" && !inside;
        if awaited || self.seen.contains(&(node, true)) || !self.seen.insert((node, inside)) {
            return;
        }
        self.nodes.insert(node);
        let inside = inside || BODIES.contains(&kind);
        self.open.extend(self.view.children(node).iter().map(|child| (*child, inside)));
        let binding = self.bindings.resolve(node).map(|binding| binding.node);
        if let Some(binding) = binding.filter(|binding| self.names.insert(*binding)) {
            let added = self.values.added.get(&binding).into_iter().flatten();
            self.open.extend(self.values.taken(binding).iter().chain(added).map(|value| (*value, false)));
        }
    }
}

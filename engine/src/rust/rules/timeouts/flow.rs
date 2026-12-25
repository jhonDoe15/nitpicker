use crate::rust::bindings::Bindings;
use crate::rust::rules::per_item::batch::within;
use crate::rust::rules::support::{View, arguments, callee, calls, holder_value, receiver};
use std::collections::HashMap;

const BODIES: &[&str] = &["closure_expression", "async_block"];
const HOLDS: &[&str] = &["Ok", "Some", "Arc::new", "Rc::new", "Box::new", "Box::pin"];

pub struct Flow<'v, 'f> {
    view: &'v View<'f>,
    pub scope: u32,
    pub site: u32,
    held: Vec<u32>,
    touches: Vec<u32>,
    itself: Vec<u32>,
}

fn is_it(view: &View, node: u32, touch: u32) -> bool {
    let mut at = touch;
    while at != node {
        let Some(outer) = view.parent(at) else { break };
        at = outer;
        let head = view.parent(at).and_then(|call| view.field(call, "function")).map_or("", |head| view.text(head));
        let given = view.kind(at) == "arguments" && !HOLDS.iter().any(|name| head.ends_with(name));
        if given || BODIES.contains(&view.kind(at)) {
            return false;
        }
    }
    true
}

pub fn waiting(view: &View, node: u32, touch: u32) -> bool {
    let mut at = touch;
    let mut waits = true;
    while at != node {
        let Some(outer) = view.parent(at) else { break };
        at = outer;
        if view.kind(at) == "await_expression" {
            waits = false;
        } else if BODIES.contains(&view.kind(at)) {
            waits = true;
        }
    }
    waits
}

impl<'v, 'f> Flow<'v, 'f> {
    pub fn of(view: &'v View<'f>, bindings: &Bindings, scope: u32, site: u32) -> Flow<'v, 'f> {
        let mut reads: HashMap<u32, Vec<u32>> = HashMap::new();
        for name in view.below(scope).filter(|node| view.kind(*node) == "identifier") {
            if let Some(binding) = bindings.resolve(name) {
                reads.entry(binding.node).or_default().push(name);
            }
        }
        let mut given: Vec<(u32, u32)> = bindings
            .all()
            .iter()
            .filter(|binding| within(view, scope, binding.node))
            .filter_map(|binding| Some((holder_value(view, binding.holder)?, binding.node)))
            .collect();
        for node in view.below(scope).filter(|node| view.kind(*node) == "assignment_expression") {
            let target = view.field(node, "left").and_then(|left| bindings.resolve(left));
            given.extend(view.field(node, "right").zip(target.map(|target| target.node)));
        }
        let mut flow = Flow { view, scope, site, held: Vec::new(), touches: vec![site], itself: vec![site] };
        loop {
            let before = flow.held.len();
            for (value, binding) in &given {
                if flow.held.contains(binding) || !flow.carried_by(*value) {
                    continue;
                }
                let used = reads.get(binding).into_iter().flatten();
                if flow.is(*value) {
                    flow.itself.extend(used.clone());
                }
                flow.held.push(*binding);
                flow.touches.extend(used);
            }
            if flow.held.len() == before {
                return flow;
            }
        }
    }

    fn carried_by(&self, value: u32) -> bool {
        let mut inside = self.touches.iter().filter(|touch| within(self.view, value, **touch));
        inside.any(|touch| waiting(self.view, value, *touch))
    }

    fn is(&self, node: u32) -> bool {
        self.itself.iter().any(|touch| within(self.view, node, *touch) && is_it(self.view, node, *touch))
    }

    pub fn touched(&self, node: u32) -> bool {
        self.touches.iter().any(|touch| within(self.view, node, *touch))
    }

    pub fn called_on(&self, names: &[&str]) -> Option<u32> {
        calls(self.view, self.scope).into_iter().find(|call| {
            callee(self.view, *call).is_some_and(|name| names.contains(&name))
                && receiver(self.view, *call).is_some_and(|on| self.is(on))
        })
    }

    pub fn passed_on(&self) -> bool {
        calls(self.view, self.scope).into_iter().flat_map(|call| arguments(self.view, call)).any(|given| {
            let inner = match self.view.kind(given) {
                "reference_expression" => self.view.field(given, "value").unwrap_or(given),
                _ => given,
            };
            self.itself.contains(&inner)
        })
    }
}

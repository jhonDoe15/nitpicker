use crate::rust::bindings::Bindings;
use crate::rust::rules::support::{View, arguments, callee, calls, holder_value, receiver};
use std::collections::{HashMap, HashSet};

pub const BODIES: &[&str] = &["closure_expression", "async_block"];
const HOLDS: &[&str] = &["Ok", "Some", "Arc::new", "Rc::new", "Box::new", "Box::pin"];
const KEEPS: &[&str] = &["build", "clone", "expect", "map_err", "unwrap", "unwrap_or_default"];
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

pub fn holds(view: &View, call: u32) -> bool {
    let head = view.field(call, "function").map_or("", |head| view.text(head));
    HOLDS.iter().any(|name| head.ends_with(name))
}

fn makes(view: &View, call: u32) -> bool {
    callee(view, call).is_some_and(|name| name.starts_with(char::is_uppercase))
}

fn still_it(view: &View, node: u32) -> bool {
    let given = view.kind(node) == "arguments" && !view.parent(node).is_some_and(|call| holds(view, call));
    !given && !BODIES.contains(&view.kind(node))
}

fn drops_its_value(view: &View, node: u32) -> bool {
    let outer = view.parent(node);
    let part = view.nodes[node as usize].field;
    match view.kind(node) {
        "let_declaration" | "let_condition" => true,
        "expression_statement" => {
            let last = outer.and_then(|block| view.children(block).last().copied());
            last != Some(node) || view.text(node).ends_with(';')
        }
        _ => outer.is_some_and(|outer| match view.kind(outer) {
            "if_expression" | "while_expression" => part == Some("condition"),
            "match_expression" | "for_expression" => part == Some("value"),
            _ => false,
        }),
    }
}

impl<'v, 'f> Flow<'v, 'f> {
    pub fn of(view: &'v View<'f>, values: &Values, (scope, site): (u32, u32), ends: &[&str]) -> Flow<'v, 'f> {
        let mut flow = Flow {
            view,
            scope,
            site,
            names: HashSet::from([site]),
            own: HashSet::new(),
        };
        let mut open = vec![site];
        while let Some(name) = open.pop() {
            let (mut at, mut waits) = (name, true);
            loop {
                flow.own.insert(at);
                for binding in values.given.get(&at).into_iter().flatten().filter(|_| waits) {
                    let used = values.reads.get(binding).into_iter().flatten();
                    open.extend(used.filter(|used| flow.names.insert(**used)));
                }
                let left = at == scope || drops_its_value(view, at);
                let Some(outer) = view.parent(at).filter(|outer| !left && still_it(view, *outer)) else {
                    break;
                };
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

    pub fn leaves(&self) -> bool {
        self.names.iter().any(|name| self.is_given_back(*name))
    }

    fn is_given_back(&self, name: u32) -> bool {
        let (view, mut at) = (self.view, name);
        while at != self.scope && !drops_its_value(view, at) {
            let Some(outer) = view.parent(at) else { return false };
            let call = view.parent(outer).filter(|call| view.kind(*call) == "call_expression");
            at = match view.kind(outer) {
                "return_expression" => return true,
                "assignment_expression" => {
                    let place = view.field(outer, "left");
                    return place.is_some_and(|place| view.kind(place) == "field_expression");
                }
                "field_expression" => {
                    match call.filter(|call| callee(view, *call).is_some_and(|by| KEEPS.contains(&by))) {
                        Some(call) => call,
                        None => return false,
                    }
                }
                "arguments" if call.is_some_and(|call| holds(view, call) || makes(view, call)) => outer,
                "arguments" | "closure_expression" | "async_block" | "reference_expression" => return false,
                _ => outer,
            };
        }
        at == self.scope
    }

    pub fn given_to(&self) -> Vec<(u32, usize)> {
        let mut found = Vec::new();
        for call in calls(self.view, self.scope)
            .into_iter()
            .filter(|call| !holds(self.view, *call))
        {
            let given = arguments(self.view, call).into_iter().enumerate();
            found.extend(
                given
                    .filter(|(_, given)| self.names.contains(&self.lent(*given)))
                    .map(|(at, _)| (call, at)),
            );
        }
        found
    }

    fn lent(&self, given: u32) -> u32 {
        let changeable = self.view.kind(given) == "reference_expression" && self.view.text(given).starts_with("&mut ");
        self.view.field(given, "value").filter(|_| changeable).unwrap_or(given)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    Chain,
    Under,
    Inside,
}

pub struct Covered<'l, 'v, 'f> {
    view: &'v View<'f>,
    bindings: &'l Bindings,
    values: &'l Values,
    seen: HashSet<(u32, Reach)>,
    open: Vec<(u32, Reach)>,
    names: HashSet<(u32, bool)>,
    pub nodes: HashSet<u32>,
}

impl<'l, 'v, 'f> Covered<'l, 'v, 'f> {
    pub fn of(view: &'v View<'f>, bindings: &'l Bindings, values: &'l Values, open: Vec<(u32, Reach)>) -> HashSet<u32> {
        let (seen, names, nodes) = (HashSet::new(), HashSet::new(), HashSet::new());
        let mut covered = Covered {
            view,
            bindings,
            values,
            seen,
            open,
            names,
            nodes,
        };
        while let Some((node, reach)) = covered.open.pop() {
            covered.visit(node, reach);
        }
        covered.nodes
    }

    fn visit(&mut self, node: u32, reach: Reach) {
        let kind = self.view.kind(node);
        let known = self.seen.contains(&(node, Reach::Inside)) || !self.seen.insert((node, reach));
        let awaited = kind == "await_expression" && reach != Reach::Inside;
        if awaited || known || reach == Reach::Chain && self.leaves_the_chain(node) {
            return;
        }
        self.nodes.insert(node);
        let inner = if BODIES.contains(&kind) { Reach::Inside } else { reach };
        self.open
            .extend(self.view.children(node).iter().map(|child| (*child, inner)));
        let (binding, chain) = (
            self.bindings.resolve(node).map(|binding| binding.node),
            reach == Reach::Chain,
        );
        if let Some(binding) = binding.filter(|binding| self.names.insert((*binding, chain))) {
            let next = if chain { Reach::Chain } else { Reach::Under };
            let added = self.values.added.get(&binding).into_iter().flatten().filter(|_| !chain);
            self.open.extend(
                self.values
                    .taken(binding)
                    .iter()
                    .chain(added)
                    .map(|value| (*value, next)),
            );
        }
    }

    fn leaves_the_chain(&self, node: u32) -> bool {
        match self.view.kind(node) {
            "arguments" => !self.view.parent(node).is_some_and(|call| holds(self.view, call)),
            "struct_expression" | "closure_expression" | "macro_invocation" => true,
            _ => drops_its_value(self.view, node),
        }
    }
}

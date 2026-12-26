//! Follows resources from the step that opens them to every way out of a body, over the flow graph with the
//! exception edges SpotBugs gives the compiled code. Each open step is a site; a site is held from its step until
//! a close of the same object. Every path is either normal or has taken an exception edge, so a site held where the
//! body ends tells whether a path without exceptions leaks it.
use super::super::Context;
use super::super::dead::flow::throws::{Thrown, handled, throws};
use crate::java::flow::cfg::{Cfg, Exit, unwrap};
use crate::java::flow::worklist::Sweep;
use crate::java::types::expr::Binding;
use crate::java::types::model::flag;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;
use tree_sitter::Node;

/// What a step does to the resources: opens a site on an object, closes every site of an object, or hands the sites
/// of one object (`inner`) over to a new one (`outer`) that now stands for them, as a wrapping stream does.
pub enum Event {
    Open(String),
    Close(String),
    Wrap { inner: String, outer: String },
}

/// How one kind of resource reads the steps of a body.
pub trait Resource {
    fn event(&self, context: &Context, step: Node, keys: &Keys) -> Option<Event>;
    /// Every event of a step, when it has more than one; `opened` holds the object each site was opened on.
    fn events(&self, context: &Context, step: Node, keys: &Keys, _opened: &[String]) -> Vec<Event> {
        self.event(context, step, keys).into_iter().collect()
    }
    /// Whether a step may open a site, whatever the values around it are.
    fn opens(&self, context: &Context, step: Node) -> bool {
        matches!(self.event(context, step, &Keys::default()), Some(Event::Open(_)))
    }
    /// Whether the result of this call is an object of its own (a site), not just "a call result".
    fn fresh(&self, _context: &Context, _call: Node) -> bool {
        false
    }
    /// What a test settles on the objects: `Some(true)` when it always holds, `Some(false)` when it never does.
    fn decided(&self, _context: &Context, _test: Node, _keys: &Keys, _opened: &[String]) -> Option<bool> {
        None
    }
    /// Whether the resource is followed through its variables: a close of a variable that holds different objects on
    /// different paths closes each of them, `null` is no object, and an object opened after an exception edge is
    /// leaked by a path without exceptions when none is taken from there on.
    fn merges(&self) -> bool {
        false
    }
    fn throws(&self, context: &Context, step: Node) -> Option<Thrown> {
        throws(context, step)
    }
    /// Whether a close of the object a site opened still misses that site.
    fn parted(&self, _context: &Context, _open: Node, _close: Node) -> bool {
        false
    }
}

/// Which object each local variable holds, by how the code names it.
#[derive(Clone, PartialEq, Default)]
pub struct Keys {
    names: BTreeMap<String, String>,
    /// The objects a variable that held different ones on joining paths may hold.
    members: BTreeMap<String, BTreeSet<String>>,
    /// The calls whose result is an object of its own.
    fresh: Rc<HashSet<usize>>,
}

impl Keys {
    /// The object a value is: a field by its name, a call result, an array element, or the step that made it.
    pub fn of(&self, context: &Context, node: Node) -> String {
        let node = unwrap(node);
        match node.kind() {
            "cast_expression" => node
                .child_by_field_name("value")
                .map_or_else(String::new, |value| self.of(context, value)),
            "identifier" => match context.resolver.binding(node, context.text(node)) {
                Some(Binding::Local(_)) => self
                    .names
                    .get(context.text(node))
                    .cloned()
                    .unwrap_or_else(|| format!("local:{}", context.text(node))),
                Some(Binding::Field(_, declaring, field))
                    if field.flags & flag::STATIC == 0 && outer(context, node, &declaring.name) =>
                {
                    format!("outer.{}", field.name)
                }
                _ => Self::field(context, node),
            },
            "field_access"
                if node
                    .child_by_field_name("field")
                    .is_some_and(|field| field.kind() == "this") =>
            {
                "outer".to_string()
            }
            "field_access" => {
                let object = node.child_by_field_name("object").map(unwrap);
                match object {
                    Some(object) if !matches!(object.kind(), "this" | "super") && valued(context, object) => {
                        let name = node
                            .child_by_field_name("field")
                            .map_or_default(|field| context.text(field));
                        format!("{}.{name}", self.of(context, object))
                    }
                    _ => Self::field(context, node),
                }
            }
            "method_invocation" if self.fresh.contains(&node.id()) => format!("value@{}", node.id()),
            "method_invocation" => "call".to_string(),
            "array_access" => "array".to_string(),
            "this" | "super" => "this".to_string(),
            _ => format!("value@{}", node.id()),
        }
    }
    /// Whether the code reads the field through the instance of a class around its own (javac's `this$0`).
    pub fn is_outer(key: &str) -> bool {
        key == "outer" || key.starts_with("outer.")
    }
    fn field(context: &Context, node: Node) -> String {
        match super::super::fields::field_key(context, node) {
            Some((class, name)) => format!("field:{class}.{name}"),
            None => format!("value@{}", node.id()),
        }
    }
    fn note(&mut self, context: &Context, step: Node, nulls: bool) {
        let (name, value) = match step.kind() {
            "variable_declarator" => (step.child_by_field_name("name"), step.child_by_field_name("value")),
            "assignment_expression"
                if step
                    .child_by_field_name("operator")
                    .is_some_and(|operator| context.text(operator) == "=") =>
            {
                let left = step
                    .child_by_field_name("left")
                    .map(unwrap)
                    .filter(|left| left.kind() == "identifier");
                let local = left.filter(|left| {
                    matches!(
                        context.resolver.binding(*left, context.text(*left)),
                        Some(Binding::Local(_))
                    )
                });
                (local, step.child_by_field_name("right"))
            }
            _ => return,
        };
        if let (Some(name), Some(value)) = (name, value) {
            if nulls && unwrap(value).kind() == "null_literal" {
                self.names.remove(context.text(name));
                return;
            }
            let key = self.of(context, value);
            self.names.insert(context.text(name).to_string(), key);
        }
    }
    fn merge(&mut self, other: &Keys) {
        for (key, objects) in &other.members {
            self.members
                .entry(key.clone())
                .or_default()
                .extend(objects.iter().cloned());
        }
        for (name, key) in &other.names {
            match self.names.get(name).cloned() {
                Some(mine) if mine != *key => {
                    let merged = format!("merged:{name}");
                    let mut objects = self.objects(&mine);
                    objects.extend(other.objects(key));
                    self.members.entry(merged.clone()).or_default().extend(objects);
                    self.names.insert(name.clone(), merged);
                }
                None => {
                    self.names.insert(name.clone(), key.clone());
                }
                _ => {}
            }
        }
    }
    fn objects(&self, key: &str) -> BTreeSet<String> {
        self.members
            .get(key)
            .cloned()
            .unwrap_or_else(|| BTreeSet::from([key.to_string()]))
    }
    /// Whether closing `key` closes sites opened on `object`: the same object, or one a merged variable may hold.
    pub fn covers(&self, key: &str, object: &str) -> bool {
        key == object || self.members.get(key).is_some_and(|objects| objects.contains(object))
    }
}

/// Whether an object names a value, not a class.
fn valued(context: &Context, object: Node) -> bool {
    matches!(
        context.resolver.receiver(object),
        Some(crate::java::types::expr::Receiver::Value(_))
    )
}

/// Whether a field of `declaring` named without an object is one of an instance around the innermost class.
fn outer(context: &Context, node: Node, declaring: &str) -> bool {
    let around = crate::java::types::scope::enclosing_types(context.resolver.scope, node);
    let Some(inner) = around.first() else { return false };
    inner != declaring && !context.resolver.index.is_subtype(inner, declaring)
}

/// Whether a `catch (Throwable)` around the block takes whatever it rethrows.
fn takes_all(context: &Context, block: &crate::java::flow::cfg::Block) -> bool {
    let named = |written: &Node| {
        context
            .resolver
            .type_node(*written)
            .is_some_and(|kind| kind.erased().name() == "java.lang.Throwable")
    };
    block
        .catches
        .iter()
        .flatten()
        .any(|catch| catch.types.iter().any(named))
}

/// Per path kind (without an exception edge, with one): whether such a path gets here, and which sites it holds.
#[derive(Clone, PartialEq)]
struct State {
    reach: [bool; 2],
    held: Vec<[bool; 2]>,
    keys: Keys,
}

impl State {
    fn merge(&mut self, other: &State) {
        for kind in 0..2 {
            self.reach[kind] |= other.reach[kind];
        }
        for (mine, theirs) in self.held.iter_mut().zip(&other.held) {
            mine[0] |= theirs[0];
            mine[1] |= theirs[1];
        }
        self.keys.merge(&other.keys);
    }
    /// The state an exception edge carries: every path through it has taken one.
    fn thrown(&self) -> State {
        let mut out = self.clone();
        out.reach = [false, self.reach[0] || self.reach[1]];
        for held in &mut out.held {
            *held = [false, held[0] || held[1]];
        }
        out
    }
}

/// How each site leaves the body: held where a path without exceptions ends, or only where others end.
pub struct Leaks<'t> {
    pub sites: Vec<Node<'t>>,
    pub normal: Vec<bool>,
    pub exceptional: Vec<bool>,
    /// Whether the body closes anything.
    pub closes: bool,
    /// Per site: whether some way from it reaches a close of any object.
    pub closed_after: Vec<bool>,
    /// Per site: the step that stands for it now, which is the last wrapper made around it.
    pub at: Vec<Node<'t>>,
}

pub fn leaks<'t>(context: &Context, graph: &Cfg<'t>, resource: &dyn Resource) -> Leaks<'t> {
    let steps = || graph.blocks.iter().flat_map(|block| &block.steps);
    let mut sites = Vec::new();
    let mut site_of = BTreeMap::new();
    for step in steps().filter(|step| resource.opens(context, **step)) {
        site_of.entry(step.id()).or_insert_with(|| {
            sites.push(*step);
            sites.len() - 1
        });
    }
    let count = sites.len();
    let at = sites.clone();
    let mut flow = Flow {
        context,
        graph,
        resource,
        site_of,
        opened: vec![String::new(); count],
        exits: Vec::new(),
        leaks: Leaks {
            sites,
            normal: vec![false; count],
            exceptional: vec![false; count],
            closes: false,
            closed_after: vec![false; count],
            at,
        },
    };
    if count == 0 {
        return flow.leaks;
    }
    let fresh = steps().filter(|step| step.kind() == "method_invocation" && resource.fresh(context, **step));
    let keys = Keys {
        fresh: Rc::new(fresh.map(Node::id).collect()),
        ..Keys::default()
    };
    flow.run(State {
        reach: [true, false],
        held: vec![[false; 2]; count],
        keys,
    });
    flow.finish()
}

struct Flow<'c, 'a, 'g, 't> {
    context: &'c Context<'a>,
    graph: &'g Cfg<'t>,
    resource: &'c dyn Resource,
    /// The number of each site, by the step that opens it.
    site_of: BTreeMap<usize, usize>,
    /// Per site, what holds the resource.
    opened: Vec<String>,
    /// What is still open where the body ends, and whether it ends normally there.
    exits: Vec<(State, bool)>,
    leaks: Leaks<'t>,
}

impl<'t> Flow<'_, '_, '_, 't> {
    fn run(&mut self, start: State) {
        let sweep = Sweep {
            blocks: self.graph.blocks.len(),
            rounds: usize::MAX,
        };
        let join = |old: &State, value: &State| {
            let mut merged = old.clone();
            merged.merge(value);
            merged
        };
        sweep.follow(start, |block, state| self.block(block, state), join);
    }

    /// The blocks that follow, each with what is open on the way there.
    fn block(&mut self, block: usize, mut state: State) -> Vec<(usize, State)> {
        let mut next = Vec::new();
        for step in &self.graph.blocks[block].steps {
            let events = self.resource.events(self.context, *step, &state.keys, &self.opened);
            let before = state.clone();
            for event in events {
                self.apply(event, *step, &mut state);
            }
            state.keys.note(self.context, *step, self.resource.merges());
            if let Some(thrown) = self.resource.throws(self.context, *step) {
                let (reached, is_caught) = self.throw(block, &before, &thrown);
                next.extend(reached);
                self.escape(&before, is_caught);
            }
        }
        next.extend(self.leave(block, state));
        next
    }

    fn apply(&mut self, event: Event, step: Node<'t>, state: &mut State) {
        match event {
            Event::Open(key) => {
                let site = self.site_of[&step.id()];
                self.opened[site] = key;
                let is_reached = state.reach[0] || state.reach[1];
                state.held[site] = if self.resource.merges() {
                    [is_reached, false]
                } else {
                    state.reach
                };
            }
            Event::Close(key) => self.close(&key, step, state),
            Event::Wrap { inner, outer } => {
                let is_inner =
                    |opened: &String| !opened.is_empty() && (*opened == inner || state.keys.covers(&inner, opened));
                let opened = self.opened.iter_mut().enumerate();
                for (site, opened) in opened.filter(|(_, opened)| is_inner(opened)) {
                    opened.clone_from(&outer);
                    self.leaks.at[site] = step;
                }
            }
        }
    }

    fn close(&mut self, key: &str, step: Node<'t>, state: &mut State) {
        let merges = self.resource.merges();
        self.leaks.closes = true;
        for (site, held) in state.held.iter_mut().enumerate() {
            self.leaks.closed_after[site] |= held[0] || held[1];
            let opened = &self.opened[site];
            let is_hit = opened == key || merges && state.keys.covers(key, opened);
            if is_hit && !self.resource.parted(self.context, self.leaks.sites[site], step) {
                *held = [false, false];
            }
        }
    }

    /// The handlers that an exception thrown in the block reaches, and whether one of them is sure to take it.
    fn throw(&self, block: usize, state: &State, thrown: &Thrown) -> (Vec<(usize, State)>, bool) {
        let (handlers, is_caught) = handled(self.context, &self.graph.blocks[block], thrown);
        let out = state.thrown();
        (handlers.into_iter().map(|to| (to, out.clone())).collect(), is_caught)
    }

    /// Notes that the body ends with an exception, unless a handler takes it.
    fn escape(&mut self, state: &State, is_taken: bool) {
        if !is_taken {
            self.exits.push((state.thrown(), false));
        }
    }

    fn leave(&mut self, block: usize, state: State) -> Vec<(usize, State)> {
        let here = &self.graph.blocks[block];
        match &here.exit {
            Exit::End if block == self.graph.end || self.graph.returns.contains(&block) => {
                self.exits.push((state, true));
                Vec::new()
            }
            Exit::End if here.steps.last().is_some_and(|step| step.kind() == "throw_statement") => Vec::new(),
            Exit::End => {
                let (reached, is_caught) = self.throw(block, &state, &Thrown::Throw(None));
                self.escape(&state, is_caught || takes_all(self.context, here));
                reached
            }
            Exit::Jump(to) => vec![(*to, state)],
            Exit::Branch(test, holds, fails) => {
                match self.resource.decided(self.context, *test, &state.keys, &self.opened) {
                    Some(true) => vec![(*holds, state)],
                    Some(false) => vec![(*fails, state)],
                    None => vec![(*holds, state.clone()), (*fails, state)],
                }
            }
            Exit::Any(all) => all.iter().map(|to| (*to, state.clone())).collect(),
        }
    }

    fn finish(mut self) -> Leaks<'t> {
        for (state, is_normal) in self.exits {
            for (site, [on_normal, on_thrown]) in state.held.into_iter().enumerate() {
                self.leaks.normal[site] |= is_normal && on_normal;
                self.leaks.exceptional[site] |= on_thrown || !is_normal && on_normal;
            }
        }
        self.leaks
    }
}

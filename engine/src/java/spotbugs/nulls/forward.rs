//! Forward over a body: what is known about the value in each path, and where a value that may be null is
//! dereferenced.
use super::copies;
use super::effects::{Check, Effect, How, Test, Unit};
use super::forget::Forget;
use super::must::{self, Bits};
use super::paths::strip;
use super::ways;
use crate::engine::source::{children, parent};
use crate::java::flow::cfg::Exit;
use std::collections::{HashMap, HashSet, VecDeque};
use tree_sitter::Node;

/// A field not read yet since the method started or since something could have changed it.
pub const ABSENT: u8 = 0;
pub const UNKNOWN: u8 = 1;
pub const NONNULL: u8 = 2;
/// Came from a method result or a field taken as possibly null.
pub const NULLABLE: u8 = 3;
pub const NULL: u8 = 4;
/// Null on one of the ways that meet here.
pub const SOME_PATH: u8 = 5;
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub tag: u8,
    pub origin: u32,
    /// The path that stands for all paths holding the very same value (a variable copied from another one), or
    /// `copies::NONE`.
    pub same: u32,
    /// Whether the value is one of two that met where ways join: SpotBugs gives such a value no variable name.
    pub phi: bool,
    /// Whether the flow stopped tracking the value (past a split, into a handler): meeting it is no new value.
    pub forgotten: bool,
    /// For a null: it came straight along a way out of a branch, past no code of its own.
    pub branch: bool,
    /// For a null on some path: it met the other values only where it came straight out of a branch.
    pub complex: bool,
    /// For a null: the way it came by ended with code that evaluates `null`, see `ways::tail`.
    pub tail: bool,
    /// For a null: it came by the way a `switch` takes when no case matches, which SpotBugs reports as a
    /// dereference on an exception path.
    pub exception: bool,
}

impl State {
    pub const fn of(tag: u8, origin: u32) -> State {
        State {
            tag,
            origin,
            same: copies::NONE,
            phi: false,
            forgotten: false,
            branch: false,
            complex: false,
            tail: false,
            exception: false,
        }
    }
}

const fn plain(tag: u8) -> State {
    State::of(tag, u32::MAX)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Returned,
    Field,
    /// A field read straight into a local variable, which the message then names.
    Kept,
    Constant,
    /// A `null` constant that a message calls "null".
    Unnamed,
    /// Null where a comparison with `null` says so.
    Tested,
    /// Null where `Objects.isNull` or `Objects.nonNull` says so.
    TestedByCall,
    /// Not null since it was dereferenced (or handed to `Objects.requireNonNull`).
    Dereferenced,
    /// Not null since a test says so.
    Proved,
    /// Not null since it was created here: `new`, a string, `this`.
    Created,
    /// Not null past an `assert` that compares it with `null` without requiring it: no redundant test is
    /// reported for it.
    Asserted,
    /// Null from a comparison, carried into an exception handler: read there, but its dereferences are not
    /// reported as the patterns here report them.
    TestedHandled,
}

impl Kind {
    pub fn is_tested(self) -> bool {
        matches!(self, Kind::Tested | Kind::TestedByCall)
    }
}

pub struct Origin {
    pub kind: Kind,
    pub name: Option<String>,
    /// The origin whose value this one is: a created value a test then proves keeps the created one.
    pub value: u32,
    /// For a created value: the callee that produced it, which SpotBugs' place for a variable holding it names.
    pub producer: Option<String>,
    /// The node the value was made at: for a field, the read.
    pub node: usize,
    /// For a null from a test: whether the value tested was a field taken as possibly null.
    pub checked_nullable: bool,
    /// For a field taken as read again where a call could have changed it: SpotBugs reads it at its next use.
    pub reread: bool,
}

pub struct Site<'a> {
    pub origin: u32,
    pub tag: u8,
    pub of: Node<'a>,
    pub path: Option<usize>,
    /// The path whose variable SpotBugs names for the value: the first local holding it, else the field.
    pub named: Option<usize>,
    pub phi: bool,
    /// For a null on some path: SpotBugs' lower priority, see `ways`.
    pub complex: bool,
    /// For a null on some path: SpotBugs' message says "null" rather than the variable, see `ways::tail`.
    pub tail: bool,
    /// For a null on some path: it came only by the way a `switch` takes when no case matches.
    pub exception: bool,
    pub at: Node<'a>,
    pub how: How,
}

type Store = Vec<State>;

fn merge(a: State, b: State) -> State {
    if a == b {
        return a;
    }
    let same = if a.same == b.same { a.same } else { copies::NONE };
    let phi = a.phi
        || b.phi
        || (!a.forgotten && !b.forgotten && a.tag != NONNULL && b.tag != NONNULL && a.origin != b.origin);
    let (branch, complex) = ways::flags(a, b);
    State {
        same,
        phi,
        branch,
        complex,
        tail: ways::tail_of(a, b),
        exception: ways::exception_of(a, b),
        ..merge_values(a, b)
    }
}

fn merge_values(a: State, b: State) -> State {
    let first = |tag: u8| {
        State::of(
            tag,
            [a, b]
                .iter()
                .filter(|side| side.tag == tag)
                .map(|side| side.origin)
                .min()
                .unwrap_or(u32::MAX),
        )
    };
    let any = |tag: u8| a.tag == tag || b.tag == tag;
    if any(ABSENT) {
        plain(ABSENT)
    } else if any(SOME_PATH) {
        first(SOME_PATH)
    } else if a.tag == NULL && b.tag == NULL {
        first(NULL)
    } else if a.tag == NONNULL && b.tag == NONNULL {
        first(NONNULL)
    } else if any(NULL) {
        State::of(SOME_PATH, first(NULL).origin)
    } else if any(NULLABLE) {
        first(NULLABLE)
    } else {
        plain(UNKNOWN)
    }
}

fn join(target: &mut Option<Store>, from: &Store) -> bool {
    let Some(known) = target else {
        *target = Some(from.clone());
        return true;
    };
    let mut changed = false;
    for (slot, other) in known.iter_mut().zip(from) {
        let merged = merge(*slot, *other);
        changed |= merged != *slot;
        *slot = merged;
    }
    changed
}

/// What crosses into an exception handler: nothing that could be reported there.
fn quiet(store: &Store) -> Store {
    store
        .iter()
        .map(|state| {
            if matches!(state.tag, NULLABLE | NULL | SOME_PATH) {
                State {
                    same: state.same,
                    forgotten: true,
                    ..plain(UNKNOWN)
                }
            } else {
                *state
            }
        })
        .collect()
}

/// A `switch` statement of the old form without `default`: SpotBugs takes the way past every case as one that
/// does not happen.
fn open_switch(file: &crate::engine::source::SourceFile, last: Option<&Node>) -> bool {
    let Some(switch) = last
        .and_then(|last| parent(*last))
        .filter(|above| above.kind() == "switch_expression")
    else {
        return false;
    };
    let cases = switch.child_by_field_name("body").map_or_default(children);
    let labels = |case: &Node| {
        children(*case)
            .into_iter()
            .filter(|part| part.kind() == "switch_label")
            .any(|label| file.text_of(label).contains("default"))
    };
    !cases.iter().any(|case| case.kind() == "switch_rule") && !cases.iter().any(labels)
}

/// What a block sends along one of its ways out.
struct Sent {
    to: usize,
    store: Store,
    /// Whether the way can be taken, by what is known of the test.
    is_taken: bool,
    /// Whether the way comes from a branch or a `switch`.
    is_split: bool,
}

impl Sent {
    fn plain(to: usize, store: Store) -> Sent {
        Sent {
            to,
            store,
            is_taken: true,
            is_split: false,
        }
    }
}

/// What each block last sent along each of its ways out. A block starts from all that reaches it, worked out again
/// whenever one of them changes: a value can become less certain as well as more.
struct Arrivals {
    start: Store,
    /// Per block, by the block that sent it and the number of the way out.
    arriving: Vec<Vec<((usize, usize), Store)>>,
    split: Vec<bool>,
    inputs: Vec<Option<Store>>,
    pending: VecDeque<usize>,
}

impl Arrivals {
    /// The next block to go through, with what is known at its start. A block whose last way in turned out to be
    /// impossible after it was put in line has nothing known, and is left out.
    fn next(&mut self) -> Option<(usize, Store)> {
        while let Some(block) = self.pending.pop_front() {
            if let Some(store) = &self.inputs[block] {
                return Some((block, store.clone()));
            }
        }
        None
    }

    /// Keeps what a block sends; the blocks for which that changes something.
    fn receive(&mut self, from: usize, sent: Vec<Sent>) -> Vec<usize> {
        let mut changed = Vec::new();
        for (ordinal, sent) in sent.into_iter().enumerate() {
            let key = (from, ordinal);
            self.split[sent.to] |= sent.is_split;
            let arriving = &mut self.arriving[sent.to];
            let at = arriving.iter().position(|(known, _)| *known == key);
            match at {
                None if !sent.is_taken => continue,
                Some(at) if !sent.is_taken => drop(arriving.remove(at)),
                Some(at) if arriving[at].1 == sent.store => continue,
                Some(at) => arriving[at].1 = sent.store,
                None => arriving.push((key, sent.store)),
            }
            changed.push(sent.to);
        }
        changed
    }

    /// Drops all that a block sent; the blocks it had reached.
    fn withdraw(&mut self, from: usize) -> Vec<usize> {
        let mut changed = Vec::new();
        for (to, arriving) in self.arriving.iter_mut().enumerate() {
            let before = arriving.len();
            arriving.retain(|((sender, _), _)| *sender != from);
            if arriving.len() != before {
                changed.push(to);
            }
        }
        changed
    }
}

pub struct Flow<'u, 'c, 'a> {
    unit: &'u Unit<'c, 'a>,
    starts: &'u [Bits],
    ends: &'u [Bits],
    values: HashMap<(usize, usize), State>,
    pub origins: Vec<Origin>,
    keys: HashMap<(usize, Kind), u32>,
    pub sites: Vec<Site<'a>>,
    /// Reads of a local variable known to be null from a comparison, with the origin of that null.
    pub loads: Vec<(usize, Node<'a>)>,
    /// Per read node: how often the pass read it, and how often it was known null then (a `finally` body is
    /// read once per way out).
    pub read_counts: HashMap<usize, (u32, u32)>,
    /// Tests of a local variable with what was known of it there: block, test node, state.
    pub checks: Vec<(usize, Node<'a>, State)>,
    /// Last resource of an empty try-with-resources: resource/ref node, path, try body, state.
    pub resource_checks: Vec<(Node<'a>, usize, Node<'a>, State)>,
    /// Where each `Dereferenced` origin was dereferenced.
    pub dereferenced: HashMap<u32, Node<'a>>,
    /// Blocks reached that end in a branch with no test of a variable or field (calls compared with `null` among them).
    pub call_checks: Vec<(usize, Node<'a>)>,
    /// The store at the normal end of the body, if reachable.
    pub end_store: Option<Store>,
    /// Whether any reachable block invalidated fields of `this`.
    pub invalidated: bool,
    collecting: bool,
    settled: bool,
    copy: usize,
    /// Set when a step dereferences a value that is certainly null: the way ends there, as SpotBugs takes it to
    /// throw, and nothing after it on that way is reported.
    ended: bool,
}

impl<'u, 'c, 'a> Flow<'u, 'c, 'a> {
    pub fn new(unit: &'u Unit<'c, 'a>, starts: &'u [Bits], ends: &'u [Bits]) -> Self {
        let (loads, checks, dereferenced, read_counts) = (Vec::new(), Vec::new(), HashMap::new(), HashMap::new());
        let values = HashMap::new();
        Flow {
            unit,
            starts,
            ends,
            values,
            origins: Vec::new(),
            keys: HashMap::new(),
            sites: Vec::new(),
            loads,
            read_counts,
            checks,
            resource_checks: Vec::new(),
            dereferenced,
            call_checks: Vec::new(),
            end_store: None,
            invalidated: false,
            collecting: false,
            settled: false,
            copy: 0,
            ended: false,
        }
    }

    fn origin(&mut self, node: usize, kind: Kind, name: Option<&str>) -> u32 {
        if let Some(known) = self.keys.get(&(node, kind)) {
            return *known;
        }
        let value = self.origins.len() as u32;
        self.origins.push(Origin {
            kind,
            name: name.map(String::from),
            value,
            producer: None,
            node,
            checked_nullable: false,
            reread: false,
        });
        self.keys.insert((node, kind), self.origins.len() as u32 - 1);
        self.origins.len() as u32 - 1
    }

    /// Whether every `return` of the body hands back a value known not to be null.
    pub fn never_null(&self, body: Node) -> bool {
        if !self.settled {
            return false;
        }
        let mut returned = Vec::new();
        let mut pending = vec![body];
        while let Some(node) = pending.pop() {
            for part in children(node) {
                match part.kind() {
                    "lambda_expression" | "class_body" => {}
                    "return_statement" => returned.push(part),
                    _ => pending.push(part),
                }
            }
        }
        !returned.is_empty()
            && returned.into_iter().all(|statement| {
                let value = children(statement)
                    .into_iter()
                    .find(|part| part.is_named() && !part.kind().ends_with("comment"));
                value.is_some_and(|value| self.value(value).tag == NONNULL)
            })
    }

    pub fn value_of(&self, node: Node) -> State {
        self.value(node)
    }

    fn value(&self, node: Node) -> State {
        let known = self
            .values
            .get(&(node.id(), self.copy))
            .or_else(|| self.values.get(&(node.id(), 0)));
        known.copied().unwrap_or(plain(UNKNOWN))
    }

    fn read(&mut self, node: Node<'a>, path: usize, store: &mut Store) -> State {
        let info = &self.unit.finder.all[path];
        let mut state = store[path];
        let reread = state.tag == NULLABLE
            && self
                .origins
                .get(state.origin as usize)
                .is_some_and(|origin| origin.reread);
        if info.checked && (info.volatile || state.tag == ABSENT || reread) {
            state = State::of(NULLABLE, self.origin(node.id(), Kind::Field, Some(&info.shown)));
            if !info.volatile {
                copies::leave(store, &self.unit.finder.all, path);
                store[path] = state;
            }
        }
        if info.null_constant && state.tag == ABSENT {
            return State::of(NULL, self.origin(node.id(), Kind::Constant, None));
        }
        if state.tag == ABSENT { plain(UNKNOWN) } else { state }
    }

    fn own(&mut self, step: Node<'a>, store: &mut Store) -> State {
        match step.kind() {
            "identifier" | "field_access" => match self.unit.reads.get(&step.id()) {
                Some(path) => {
                    let state = self.read(step, *path, store);
                    self.note_load(*path, step, state);
                    state
                }
                None => plain(UNKNOWN),
            },
            "null_literal" => {
                // `null` stored by a statement of its own takes the variable's name in a message; anywhere else it is "null".
                let stored = parent(step)
                    .is_some_and(|above| matches!(above.kind(), "variable_declarator" | "assignment_expression"));
                // A cast `null` is a value SpotBugs cannot name: its message and place say "?".
                let cast = parent(step).is_some_and(|above| above.kind() == "cast_expression");
                let name = if stored {
                    None
                } else if cast {
                    Some("?")
                } else {
                    Some("null")
                };
                State::of(NULL, self.origin(step.id(), Kind::Constant, name))
            }
            "method_invocation" if self.unit.nonnull_calls.contains_key(&step.id()) => self.created(step),
            "method_invocation" if self.unit.nullable_calls.contains_key(&step.id()) => {
                let called = self.unit.nullable_calls.get(&step.id()).cloned();
                let origin = self.origin(step.id(), Kind::Returned, called.as_deref());
                State::of(NULLABLE, origin)
            }
            "parenthesized_expression" | "cast_expression" => {
                let inner = strip(step);
                if inner == step {
                    plain(UNKNOWN)
                } else {
                    self.value(inner)
                }
            }
            "ternary_expression" => {
                let arm = |name: &str| {
                    step.child_by_field_name(name)
                        .map_or(plain(UNKNOWN), |arm| self.value(arm))
                };
                let alternative = State {
                    branch: true,
                    ..arm("alternative")
                };
                merge(
                    State {
                        branch: false,
                        ..arm("consequence")
                    },
                    alternative,
                )
            }
            "assignment_expression" => {
                let plain_store = step
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "=");
                step.child_by_field_name("right")
                    .filter(|_| plain_store)
                    .map_or(plain(UNKNOWN), |right| self.value(right))
            }
            "lambda_expression" => {
                self.captures(step, store);
                self.created(step)
            }
            "this"
            | "object_creation_expression"
            | "array_creation_expression"
            | "string_literal"
            | "class_literal" => self.created(step),
            _ => plain(UNKNOWN),
        }
    }

    fn effect(&mut self, effect: &Effect<'a>, step: Node<'a>, store: &mut Store) {
        match effect {
            Effect::Deref { of, path, at, how } => {
                let value = self.value(*of);
                let handled = self.is_handled_null(&value);
                if self.collecting && value.tag >= NULLABLE && !handled {
                    self.sites.push(Site {
                        origin: value.origin,
                        tag: value.tag,
                        of: *of,
                        path: *path,
                        named: path.map(|path| copies::named(store, path)),
                        phi: value.phi,
                        complex: value.complex,
                        tail: value.tail,
                        exception: value.exception,
                        at: *at,
                        how: *how,
                    });
                }
                if let Some(path) = path {
                    self.dereferences(*path, *at, store);
                }
                self.ended |= value.tag == NULL && !handled;
            }
            Effect::Assign { to, from, sources } => {
                let read = from.filter(|from| matches!(strip(*from).kind(), "identifier" | "field_access"));
                let source = read.and(match sources[..] {
                    [source] => Some(source),
                    _ => None,
                });
                self.assign(*to, (*from, source), store);
            }
            Effect::Invalidate(forget) => self.invalidate(forget, step, store),
            Effect::Checked(path, Check::Required) => self.dereferences(*path, step, store),
            Effect::Checked(path, check) => {
                if store[*path].tag != NONNULL {
                    let kind = if *check == Check::Implied {
                        Kind::Proved
                    } else {
                        Kind::Asserted
                    };
                    let state = State::of(NONNULL, self.origin(step.id(), kind, None));
                    copies::set(store, *path, state);
                }
            }
            Effect::Asserted => {
                for state in store
                    .iter_mut()
                    .filter(|state| matches!(state.tag, NULLABLE | SOME_PATH))
                {
                    *state = plain(UNKNOWN);
                }
            }
            Effect::MayBeNull(path) => {
                if matches!(store[*path].tag, ABSENT | UNKNOWN | NULLABLE) {
                    let named = &self.unit.finder.all[copies::named(store, *path)];
                    let origin = self.origin(step.id(), Kind::Tested, Some(&named.shown));
                    copies::set(store, *path, State::of(SOME_PATH, origin));
                }
            }
        }
    }

    /// Whether a value is a null the code around it already deals with.
    fn is_handled_null(&self, value: &State) -> bool {
        value.tag == NULL
            && self
                .origins
                .get(value.origin as usize)
                .is_some_and(|origin| origin.kind == Kind::TestedHandled)
    }

    /// Stores the value of `from` in a path; `source` is the one path it reads.
    fn assign(&mut self, to: usize, (from, source): (Option<Node<'a>>, Option<usize>), store: &mut Store) {
        let unit = self.unit;
        let paths = &unit.finder.all;
        let mut value = from.map_or(plain(UNKNOWN), |from| self.value(from));
        let kept = value.tag == NULLABLE && self.origins[value.origin as usize].kind == Kind::Field && !paths[to].field;
        if let Some(from) = from.filter(|_| kept && source.is_some_and(|source| paths[source].field)) {
            value.origin = self.origin(from.id(), Kind::Kept, Some(&paths[to].shown));
        }
        copies::leave(store, paths, to);
        store[to] = State {
            same: copies::NONE,
            ..if paths[to].volatile { plain(ABSENT) } else { value }
        };
        if let Some(source) = source.filter(|source| *source != to && !paths[to].volatile && !paths[*source].volatile) {
            self.copy(to, source, store);
        }
        self.unset(&unit.dependents[to], store);
    }

    /// Notes that the path now holds what `source` holds.
    fn copy(&self, to: usize, source: usize, store: &mut Store) {
        if store[source].tag == ABSENT {
            store[source] = State {
                same: store[source].same,
                ..plain(UNKNOWN)
            };
        }
        copies::copy(store, &self.unit.finder.all, to, source);
    }

    /// Forgets the paths until they are read again.
    fn unset(&self, forgotten: &[usize], store: &mut Store) {
        for path in forgotten {
            copies::leave(store, &self.unit.finder.all, *path);
            store[*path] = plain(ABSENT);
        }
    }

    fn invalidate(&mut self, forget: &Forget, step: Node<'a>, store: &mut Store) {
        let unit = self.unit;
        let paths = &unit.finder.all;
        if self.collecting && matches!(forget, Forget::Own | Forget::Everything | Forget::Stores(_)) {
            self.invalidated = true;
        }
        let (forgotten, reached) = unit.forgotten(forget);
        self.unset(&reached, store);
        for path in &forgotten {
            if store[*path].tag == ABSENT {
                continue;
            }
            // A field seen before is taken as read again right here, not at its next use.
            copies::leave(store, paths, *path);
            store[*path] = if paths[*path].checked {
                let origin = self.origin(step.id() ^ (*path << 40), Kind::Field, Some(&paths[*path].shown));
                self.origins[origin as usize].reread = true;
                State::of(NULLABLE, origin)
            } else {
                plain(UNKNOWN)
            };
        }
    }

    /// What crosses into an exception handler: nothing that could be reported there, but a null known from a
    /// comparison is still known.
    fn handled(&mut self, store: &Store) -> Store {
        let mut out = quiet(store);
        for (slot, state) in out.iter_mut().zip(store) {
            let origin = self.origins.get(state.origin as usize).filter(|_| state.tag == NULL);
            let Some(origin) = origin.filter(|origin| matches!(origin.kind, Kind::Tested | Kind::TestedHandled)) else {
                continue;
            };
            let name = origin.name.clone();
            *slot = State::of(
                NULL,
                self.origin(state.origin as usize | 1 << 50, Kind::TestedHandled, name.as_deref()),
            );
        }
        out
    }

    fn created(&mut self, step: Node<'a>) -> State {
        let origin = self.origin(step.id(), Kind::Created, None);
        if let Some(label) = self.unit.producers.get(&step.id()) {
            self.origins[origin as usize].producer = Some(label.clone());
        }
        State::of(NONNULL, origin)
    }

    /// A value becomes known not to be null where it is dereferenced, unless it already was.
    /// A comparison `== null` whose null way only throws a new `NullPointerException`: SpotBugs takes the throw as a
    /// dereference of the value compared, reported when it may already be null on some path before the test.
    fn thrown_test(&mut self, block: usize, condition: Node<'a>, store: &Store) {
        let Some(test) = &self.unit.tests[block] else { return };
        let state = store[test.path];
        if state.tag != SOME_PATH {
            return;
        }
        let condition = strip(condition);
        let Some(of) = [
            condition.child_by_field_name("left"),
            condition.child_by_field_name("right"),
        ]
        .into_iter()
        .flatten()
        .find(|side| strip(*side).kind() != "null_literal") else {
            return;
        };
        self.sites.push(Site {
            origin: state.origin,
            tag: state.tag,
            of,
            path: Some(test.path),
            named: Some(copies::named(store, test.path)),
            phi: state.phi,
            complex: state.complex,
            tail: state.tail,
            exception: state.exception,
            at: of,
            how: How::Other,
        });
    }

    fn dereferences(&mut self, path: usize, at: Node<'a>, store: &mut Store) {
        if store[path].tag == NONNULL {
            return;
        }
        let origin = self.origin(at.id(), Kind::Dereferenced, None);
        self.dereferenced.insert(origin, at);
        copies::set(store, path, State::of(NONNULL, origin));
    }

    fn note_load(&mut self, path: usize, at: Node<'a>, state: State) {
        let tested = state.tag == NULL
            && self
                .origins
                .get(state.origin as usize)
                .is_some_and(|origin| matches!(origin.kind, Kind::Tested | Kind::TestedHandled));
        if !self.collecting || self.unit.finder.all[path].field {
            return;
        }
        let counted = self.read_counts.entry(at.id()).or_default();
        counted.0 += 1;
        if tested {
            counted.1 += 1;
            self.loads.push((state.origin as usize, at));
        }
    }

    /// The local variables a lambda captures are read where the lambda is made.
    fn captures(&mut self, lambda: Node<'a>, store: &mut Store) {
        let Some(body) = lambda.child_by_field_name("body") else {
            return;
        };
        let mut found = Vec::new();
        crate::engine::source::walk(body, |node| {
            let named = node.kind() == "identifier"
                && parent(node).is_none_or(|above| {
                    above.kind() != "field_access" || above.child_by_field_name("field") != Some(node)
                });
            if named {
                found.push(node);
            }
        });
        for node in found {
            let name = self.unit.finder.context.file.text_of(node);
            if let Some(path) = self
                .unit
                .finder
                .all
                .iter()
                .position(|path| !path.field && path.key == name)
            {
                let state = store[path];
                self.note_load(path, node, state);
            }
        }
    }

    /// Runs the steps of a block. Returns everything an exception leaving the block could carry.
    fn steps(&mut self, block: usize, store: &mut Store) -> Store {
        let unit = self.unit;
        self.copy = unit.cfg.blocks[block].copy;
        self.ended = false;
        if ways::own_code(unit, block) {
            ways::clear(store);
        }
        let mut thrown = store.clone();
        for (position, step) in unit.cfg.blocks[block].steps.iter().enumerate() {
            let mut valued = false;
            for effect in &unit.effects[block][position] {
                // A step that dereferences its own value does so after working that value out.
                if matches!(effect, Effect::Deref { of, .. } if of == step) && !valued {
                    let value = self.own(*step, store);
                    self.values.insert((step.id(), self.copy), value);
                    valued = true;
                }
                self.effect(effect, *step, store);
                if self.ended {
                    break;
                }
            }
            if !valued {
                let value = self.own(*step, store);
                self.values.insert((step.id(), self.copy), value);
            }
            if self.collecting
                && let Some(&(path, try_body)) = unit.resource_checks.get(&step.id())
            {
                self.resource_checks.push((*step, path, try_body, store[path]));
            }
            for (slot, now) in thrown.iter_mut().zip(store.iter()) {
                *slot = merge(*slot, *now);
            }
            if self.ended {
                break;
            }
        }
        thrown
    }

    /// Past a point where the flow splits, a value that only may be null stays worth reporting only when it is
    /// dereferenced whichever way the flow goes.
    fn fade(&self, block: usize, store: &mut Store) {
        for (path, state) in store.iter_mut().enumerate() {
            if matches!(state.tag, NULLABLE | SOME_PATH) && !must::has(&self.ends[block], path) {
                *state = State {
                    same: state.same,
                    forgotten: true,
                    ..plain(UNKNOWN)
                };
            }
        }
    }

    /// A `null` that is still certain where a branch of the flow starts, and dereferenced on every way from
    /// there: the message then says "null" instead of naming the variable.
    fn unnamed(&mut self, block: usize, store: &mut Store) {
        for path in 0..store.len() {
            let state = store[path];
            let constant = state.tag == NULL
                && self.origins[state.origin as usize].kind == Kind::Constant
                && !self.unit.cfg.blocks[block].steps.is_empty();
            if constant && self.origins[state.origin as usize].name.is_none() && must::has(&self.starts[block], path) {
                store[path].origin = self.origin(state.origin as usize, Kind::Unnamed, Some("null"));
            }
        }
    }

    pub fn run(&mut self) {
        self.run_with(&HashSet::new());
    }

    pub fn run_with(&mut self, null_fields: &HashSet<String>) {
        let Some(inputs) = self.settle(null_fields) else {
            return;
        };
        self.settled = true;
        self.collecting = true;
        let throws: Vec<usize> = match self.unit.mode {
            super::effects::Mode::Report => {
                let found = must::null_throws(self.unit, false).into_iter();
                found.map(|(block, _)| block).collect()
            }
            _ => Vec::new(),
        };
        for (block, input) in inputs.into_iter().enumerate() {
            if let Some(store) = input {
                self.collect(block, store, throws.contains(&block));
            }
        }
    }

    /// What is known at the start of the body.
    fn start(&mut self, null_fields: &HashSet<String>) -> Store {
        let unit = self.unit;
        let mut start = vec![plain(ABSENT); unit.finder.all.len()];
        for parameter in &unit.parameters {
            start[*parameter] = plain(UNKNOWN);
        }
        for (path, info) in unit.finder.all.iter().enumerate() {
            if info.field && !info.volatile && null_fields.contains(&info.key) {
                start[path] = State::of(NULL, self.origin(path | (1 << 52), Kind::Constant, None));
            }
        }
        start
    }

    /// What is known at the start of each block once nothing changes any more; none when that takes too long:
    /// better nothing than findings from a half-worked state.
    fn settle(&mut self, null_fields: &HashSet<String>) -> Option<Vec<Option<Store>>> {
        let unit = self.unit;
        let count = unit.cfg.blocks.len();
        let start = self.start(null_fields);
        let mut arrivals = Arrivals {
            arriving: vec![Vec::new(); count],
            split: vec![false; count],
            inputs: vec![None; count],
            pending: VecDeque::from([0]),
            start,
        };
        arrivals.inputs[0] = Some(arrivals.start.clone());
        for _ in 0..count * 40 + 200 {
            let Some((block, mut store)) = arrivals.next() else {
                return Some(arrivals.inputs);
            };
            copies::normalize(&mut store, &unit.finder.all);
            let sent = self.sent(block, store);
            let changed = arrivals.receive(block, sent);
            self.meet(&mut arrivals, changed);
        }
        arrivals.next().is_none().then_some(arrivals.inputs)
    }

    /// What the block sends along each of its ways out.
    fn sent(&mut self, block: usize, mut store: Store) -> Vec<Sent> {
        let code = &self.unit.cfg.blocks[block];
        let thrown = self.steps(block, &mut store);
        let mut sent = match &code.exit {
            _ if self.ended => Vec::new(),
            Exit::End => Vec::new(),
            Exit::Jump(to) => vec![Sent::plain(*to, store)],
            Exit::Branch(_, holds, fails) => self.branched(block, store, (*holds, *fails)),
            Exit::Any(all) => self.switched(block, store, all),
        };
        let handled = self.handled(&thrown);
        let handlers = code.catches.iter().flatten();
        sent.extend(handlers.map(|handler| Sent::plain(handler.block, handled.clone())));
        sent
    }

    fn branched(&mut self, block: usize, mut store: Store, (holds, fails): (usize, usize)) -> Vec<Sent> {
        let unit = self.unit;
        let test = unit.tests[block].as_ref();
        let is_nullable = test.is_some_and(|test| {
            let state = store[test.path];
            let origin = self.origins.get(state.origin as usize);
            state.tag == NULLABLE && origin.is_some_and(|origin| matches!(origin.kind, Kind::Field | Kind::Kept))
        });
        self.fade(block, &mut store);
        let known = test
            .filter(|test| store[test.path].tag == NONNULL && !unit.finder.all[test.path].volatile)
            .and_then(|test| test.null_holds);
        let (mut held, mut failed) = (store.clone(), store);
        if let Some(test) = test {
            self.learn(test, is_nullable, (&mut held, &mut failed));
        }
        ways::mark(&mut held);
        ways::mark(&mut failed);
        let way = |to, store, is_taken| Sent {
            to,
            store,
            is_taken,
            is_split: true,
        };
        vec![
            way(holds, held, known != Some(true)),
            way(fails, failed, known != Some(false)),
        ]
    }

    /// Writes what a test says about its value into the stores of its two ways out.
    fn learn(&mut self, test: &Test, is_nullable: bool, (held, failed): (&mut Store, &mut Store)) {
        let unit = self.unit;
        let shown = &unit.finder.all[copies::named(held, test.path)].shown;
        let kind = if test.compared {
            Kind::Tested
        } else {
            Kind::TestedByCall
        };
        let null = State::of(NULL, self.origin(test.node, kind, Some(shown)));
        if is_nullable {
            self.origins[null.origin as usize].checked_nullable = true;
        }
        let proved = self.proved(test, held);
        let (on_hold, on_fail) = match test.null_holds {
            Some(true) => (null, proved),
            Some(false) => (proved, null),
            None => (proved, failed[test.path]),
        };
        copies::set(held, test.path, on_hold);
        copies::set(failed, test.path, on_fail);
        self.bind(test, held);
    }

    /// The locals a pattern binds are not null.
    fn bind(&mut self, test: &Test, held: &mut Store) {
        for (bound, accessor) in &test.binds {
            let full = &self.unit.finder.all[*bound].full;
            let known = State::of(NONNULL, self.origin(test.node, Kind::Proved, Some(full)));
            let origin = &mut self.origins[known.origin as usize];
            if origin.producer.is_none() {
                origin.producer.clone_from(accessor);
            }
            copies::set(held, *bound, known);
        }
    }

    /// The tested value where the test says that it is not null.
    fn proved(&mut self, test: &Test, store: &Store) -> State {
        let unit = self.unit;
        let before = store[test.path];
        let origin = self.origins.get(before.origin as usize);
        let created = origin
            .filter(|origin| origin.kind == Kind::Created)
            .map(|origin| origin.value);
        let returned = origin
            .filter(|origin| origin.kind == Kind::Returned)
            .and_then(|origin| origin.name.clone());
        if before.tag == NONNULL && created.is_none() {
            return before;
        }
        let full = &unit.finder.all[copies::named(store, test.path)].full;
        let proved = State::of(NONNULL, self.origin(test.node, Kind::Proved, Some(full)));
        let origin = &mut self.origins[proved.origin as usize];
        match created {
            Some(value) if before.tag == NONNULL => origin.value = value,
            _ if origin.producer.is_none() => {
                let made = unit
                    .made
                    .iter()
                    .filter(|(path, end, _)| *path == test.path && *end <= test.at);
                let made = made.max_by_key(|(_, end, _)| *end).map(|(_, _, label)| label.clone());
                origin.producer = returned.or(made);
            }
            _ => {}
        }
        proved
    }

    fn switched(&mut self, block: usize, mut store: Store, all: &[usize]) -> Vec<Sent> {
        self.fade(block, &mut store);
        ways::mark(&mut store);
        let file = self.unit.finder.context.file;
        let last = self.unit.cfg.blocks[block].steps.last();
        let unmatched = open_switch(file, last).then_some(all.len());
        let default = ways::default_case(file, last);
        let ways = all.iter().enumerate().map(|(position, to)| {
            let mut way = if unmatched == Some(position + 1) {
                ways::unmatched(&store, quiet(&store))
            } else {
                store.clone()
            };
            if default == Some(position) {
                ways::unmatched_nulls(&mut way);
            }
            Sent {
                is_split: true,
                ..Sent::plain(*to, way)
            }
        });
        ways.collect()
    }

    /// Works out again what is known at the start of the blocks that something else reaches now.
    fn meet(&mut self, arrivals: &mut Arrivals, mut changed: Vec<usize>) {
        while let Some(to) = changed.pop() {
            let mut input = (to == 0).then(|| arrivals.start.clone());
            let materialized = ways::materialized(self.unit, to);
            for ((sender, _), store) in &arrivals.arriving[to] {
                join(&mut input, &ways::arrived(self.unit, *sender, store, materialized));
            }
            let is_one_way = arrivals.split[to] && arrivals.arriving[to].len() == 1;
            if let Some(input) = input.as_mut().filter(|_| is_one_way) {
                self.unnamed(to, input);
            }
            if input == arrivals.inputs[to] {
                continue;
            }
            if input.is_none() {
                changed.extend(arrivals.withdraw(to));
            }
            arrivals.inputs[to] = input;
            if !arrivals.pending.contains(&to) {
                arrivals.pending.push_back(to);
            }
        }
    }

    /// Goes over a block once more, now that all is settled, to note what is reported.
    fn collect(&mut self, block: usize, mut store: Store, throws: bool) {
        let unit = self.unit;
        self.steps(block, &mut store);
        if block == unit.cfg.end {
            self.end_store = Some(store.clone());
        }
        let Exit::Branch(condition, ..) = &unit.cfg.blocks[block].exit else {
            return;
        };
        if throws {
            self.thrown_test(block, *condition, &store);
        }
        match &unit.tests[block] {
            Some(test) if test.compared => {
                let is_constant = unit.finder.all[test.path].null_constant;
                let tested = match store[test.path] {
                    absent if absent.tag == ABSENT && is_constant => plain(NULL),
                    known => known,
                };
                self.checks.push((block, *condition, tested));
            }
            Some(_) => {}
            None => self.call_checks.push((block, *condition)),
        }
    }
}

//! What each step of a body does to the values it works with: dereferences, stores, tests, and calls that can
//! change the fields of the object the method runs on.
use super::super::Context;
use super::forget::{self, Forget};
use super::paths::{Finder, strip};
use super::{jdk, marks};
use crate::engine::source::{children, named_children, parent};
use crate::java::flow::cfg::{self, Cfg, Exit};
use crate::java::helpers::arguments;
use crate::java::types::expr::{Call, Receiver};
use crate::java::types::model::{Method, Type, flag};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// Why a path is not null after a step.
#[derive(Clone, Copy, PartialEq)]
pub enum Check {
    /// Handed to `Objects.requireNonNull`, which counts as a dereference.
    Required,
    /// An `assert` whose condition holds only when it is not null (`x != null`, alone or joined by `&&`).
    Implied,
    /// Compared with `null` somewhere else in an `assert`.
    Compared,
    /// Locked on with `synchronized` where locking does not count as a dereference.
    Locked,
}

#[derive(Clone, Copy, PartialEq)]
pub enum How {
    /// A method is called on the value.
    Call,
    /// The value is handed to a method that dereferences that parameter on every path.
    Parameter,
    /// A field or an array element is read or written through the value, or it is unboxed, iterated, locked on,
    /// switched on or thrown: none of these has a line of its own in the class file.
    Other,
    /// The value is returned from a method whose result is marked never null.
    Return,
}

pub enum Effect<'a> {
    Deref {
        of: Node<'a>,
        path: Option<usize>,
        at: Node<'a>,
        how: How,
    },
    /// A path takes the value of an expression, or a value nothing is known about.
    Assign {
        to: usize,
        from: Option<Node<'a>>,
        sources: Vec<usize>,
    },
    /// A step that makes SpotBugs forget fields, see `forget`.
    Invalidate(Forget),
    /// The path is not null afterwards, or the step did not finish: `Objects.requireNonNull`, an assertion.
    Checked(usize, Check),
    /// An `assert` was passed: SpotBugs reports nothing later for a value that only may be null here.
    Asserted,
    /// A non-short-circuit `== null` test inside `|` in a loop condition: after it, the path may be null on one
    /// of the paths that meet before the right-hand side runs.
    MayBeNull(usize),
}

/// How much a body is worked out for.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// For the parameters it dereferences: what callees dereference is worked out, not what they return.
    Dereferences,
    /// For what it returns: everything about callees is worked out.
    Returns,
    /// For reporting: whether a callee never returns null is worked out only when the body tests for null.
    Report,
}

/// Whether something in a body can be null where it is dereferenced: a `null`, a test for null, a result or a
/// field taken as possibly null. Bodies without any are not worked out.
pub fn may_hold_null<'c, 'a>(shared: &Shared<'c, 'a>, class: &'c str, body: Node<'a>) -> bool {
    let context = shared.context;
    let mut finder = Finder::new(context, class);
    let mut found = false;
    crate::engine::source::walk(body, |node| {
        if found {
            return;
        }
        found = match node.kind() {
            "null_literal" => true,
            "method_invocation" => {
                let named = node.child_by_field_name("name").map(|name| context.text(name));
                matches!(named, Some("isNull" | "nonNull"))
                    || context
                        .resolver
                        .resolve_call(node)
                        .is_some_and(|call| shared.marked(&call))
            }
            "identifier" | "field_access" => finder
                .of(node)
                .is_some_and(|path| finder.all[path].checked || finder.all[path].null_constant),
            _ => false,
        };
    });
    found
}

/// A call that hands values to a method that may dereference them, waiting until the body is read.
pub struct Handed<'a> {
    block: usize,
    position: usize,
    /// Where the dereferences go among the effects of the step.
    index: usize,
    call: Call,
    step: Node<'a>,
    at: Node<'a>,
}

/// A branch on whether a path is null.
pub struct Test {
    pub path: usize,
    /// A comparison with `null`, not a call such as `Objects.isNull` or an `instanceof`.
    pub compared: bool,
    /// `Some(true)`: null where the test holds. `None`: only known not to be null where it holds (`instanceof`).
    pub null_holds: Option<bool>,
    pub node: usize,
    /// Where the test starts in the source.
    pub at: usize,
    /// Bindings of a record pattern in an `instanceof` that narrow the component's type: known not to be null where
    /// the test holds, as the type test is false for null.
    pub binds: Vec<(usize, Option<String>)>,
}

/// What is shared by the bodies of one file.
pub struct Shared<'c, 'a> {
    pub context: &'c Context<'a>,
    summaries: RefCell<HashMap<usize, u64>>,
    /// Summaries worked out without meeting a method still being worked out: the same whatever asked for them.
    pub settled: RefCell<Vec<(Call, u64)>>,
    /// Summaries that may say too little, kept while the outermost method is worked out so that each body is
    /// built once for it; kept for good once `MOST` bodies were built.
    passing: RefCell<HashMap<usize, u64>>,
    /// The methods being worked out, outermost first.
    running: RefCell<Vec<usize>>,
    /// Set when a summary met a method still being worked out or the limits below, so it may say too little.
    cut: Cell<bool>,
    built: Cell<u32>,
    marked: RefCell<HashMap<(String, String, String), bool>>,
    nonnull_parameters: RefCell<HashMap<(String, String, String), u64>>,
    overridden: RefCell<HashMap<(String, String, usize), bool>>,
    never_null: RefCell<HashMap<usize, bool>>,
    proving: RefCell<Vec<usize>>,
    /// The calls of the file, for the parameters no caller hands null to.
    pub calls: super::given::Calls<'a>,
}

/// How deep calls are followed, and after how many bodies worked out for one class summaries that may say too
/// little are no longer worked out again.
const DEEPEST: usize = 48;
const MOST: u32 = 4000;
const BOXES: &[&str] = &[
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Boolean",
];
const PRIMITIVES: &[&str] = &["integral_type", "floating_point_type", "boolean_type"];

/// Whether a block holds no statements (javac omits the catch-Throwable/addSuppressed wrapper for the last
/// resource of an empty try-with-resources, leaving a plain `if (r != null) r.close();`).
fn empty_block(body: Node) -> bool {
    named_children(body)
        .into_iter()
        .all(|part| part.kind() == "empty_statement" || part.kind().ends_with("comment"))
}

fn first_code_child(node: Node<'_>) -> Option<Node<'_>> {
    let mut parts = named_children(node).into_iter();
    parts.find(|part| !part.kind().ends_with("comment"))
}

/// If `resource` is the last resource of a try-with-resources with an empty body, returns that body.
fn empty_try_resource(resource: Node<'_>) -> Option<Node<'_>> {
    let spec = parent(resource).filter(|above| above.kind() == "resource_specification")?;
    let last = named_children(spec)
        .into_iter()
        .rfind(|part| part.kind() == "resource")?;
    if last.id() != resource.id() {
        return None;
    }
    let try_stmt = parent(spec).filter(|above| above.kind() == "try_with_resources_statement")?;
    try_stmt.child_by_field_name("body").filter(|body| empty_block(*body))
}

impl<'c, 'a> Shared<'c, 'a> {
    pub fn new(context: &'c Context<'a>) -> Self {
        Shared {
            context,
            summaries: RefCell::default(),
            settled: RefCell::default(),
            passing: RefCell::default(),
            running: RefCell::default(),
            cut: Cell::new(false),
            built: Cell::new(0),
            marked: RefCell::default(),
            nonnull_parameters: RefCell::default(),
            overridden: RefCell::default(),
            never_null: RefCell::default(),
            proving: RefCell::default(),
            calls: Default::default(),
        }
    }

    /// Starts the next class: the count of bodies worked out and the summaries that may say too little are per class.
    pub fn next_class(&self) {
        self.built.set(0);
        self.passing.borrow_mut().clear();
    }

    fn key(call: &Call) -> (String, String, usize) {
        (
            call.declaring.clone(),
            call.method.name.clone(),
            call.method.parameters.len(),
        )
    }

    /// Whether the call's result is taken as possibly null.
    pub fn marked(&self, call: &Call) -> bool {
        let key = (
            call.receiver.name(),
            format!("{}.{}", call.declaring, call.method.name),
            format!("{:?}", call.method.parameters),
        );
        if let Some(known) = self.marked.borrow().get(&key) {
            return *known;
        }
        let index = self.context.resolver.index;
        let found = marks::method(index, &call.declaring, &call.method) || jdk::returns_null(index, call);
        self.marked.borrow_mut().insert(key, found);
        found
    }

    /// A bit per parameter of the called method marked never null, which SpotBugs takes as dereferenced.
    pub fn nonnull_parameters(&self, call: &Call) -> u64 {
        let key = (
            call.declaring.clone(),
            call.method.name.clone(),
            format!("{:?}", call.method.parameters),
        );
        if let Some(known) = self.nonnull_parameters.borrow().get(&key) {
            return *known;
        }
        let found = marks::nonnull_parameters(self.context.resolver.index, &call.declaring, &call.method);
        self.nonnull_parameters.borrow_mut().insert(key, found);
        found
    }

    fn overridden(&self, call: &Call) -> bool {
        let key = Self::key(call);
        if let Some(known) = self.overridden.borrow().get(&key) {
            return *known;
        }
        let found = self.context.resolver.index.overridden_in_sources(&key.0, &key.1, key.2);
        self.overridden.borrow_mut().insert(key, found);
        found
    }

    fn declaration(&self, class: Node<'a>, method: &Method) -> Option<Node<'a>> {
        super::super::halts::declaration(self.context, class, method)
    }

    /// The parameters of a member: those of the record for its compact constructor.
    fn parameters(class: Node<'a>, member: Node<'a>) -> Option<Node<'a>> {
        super::super::halts::parameters(class, member)
    }

    /// Whether the called method never returns null: a JDK method SpotBugs knows so, or a method of this file
    /// that no class of the run overrides and whose every `return` hands back a value known not to be null.
    pub fn never_null(&self, call: &Call) -> bool {
        let index = self.context.resolver.index;
        if jdk::object_never_null(call) || marks::nonnull_result(index, &call.declaring, &call.method) {
            return true;
        }
        let Some(class) = self.context.classes.get(&call.declaring) else {
            return self
                .context
                .elsewhere
                .never_null(self.context.project, call)
                .unwrap_or_else(|| jdk::never_null(index, call));
        };
        let Some(declaration) = self.declaration(*class, &call.method) else {
            return false;
        };
        if let Some(known) = self.never_null.borrow().get(&declaration.id()) {
            return *known;
        }
        if self.proving.borrow().contains(&declaration.id()) || self.proving.borrow().len() >= DEEPEST {
            return false;
        }
        let final_class = index
            .get(&call.declaring)
            .is_some_and(|info| info.flags & flag::FINAL != 0);
        let fixed =
            call.method.is_static || call.method.is_private || call.method.flags & flag::FINAL != 0 || final_class;
        let Some(body) = declaration
            .child_by_field_name("body")
            .filter(|_| fixed || !self.overridden(call))
        else {
            return false;
        };
        self.proving.borrow_mut().push(declaration.id());
        let unit = Unit::build(
            self,
            &call.declaring,
            body,
            Self::parameters(*class, declaration),
            Mode::Returns,
        );
        let (starts, ends) = super::must::run(&unit);
        let mut flow = super::forward::Flow::new(&unit, &starts, &ends);
        flow.run();
        let found = flow.never_null(body);
        self.proving.borrow_mut().pop();
        self.never_null.borrow_mut().insert(declaration.id(), found);
        found
    }

    /// A bit per parameter the called method dereferences on every path that leaves it normally. Only for
    /// methods of this file that no class of the run overrides.
    pub fn summary(&self, call: &Call) -> u64 {
        let Some(class) = self.context.classes.get(&call.declaring) else {
            let elsewhere = self.context.elsewhere.dereferences(self.context.project, call);
            return elsewhere.unwrap_or_else(|| jdk::dereferenced(self.context.resolver.index, call));
        };
        // What a method with a variable number of parameters does to its array is not counted: SpotBugs reports
        // nothing for the array javac builds from the arguments, only for the parameters before it.
        let varargs = if call.method.varargs {
            !(1u64 << (call.method.parameters.len() - 1).min(63))
        } else {
            !0
        };
        self.declaration(*class, &call.method)
            .map_or(0, |declaration| self.summed_up(call, *class, declaration) & varargs)
    }

    /// What a method of the run dereferences. While a method is being worked out, a call back into it counts as
    /// dereferencing nothing. What was worked out with such an answer inside is kept only for the outermost method:
    /// the others are asked again later.
    fn summed_up(&self, call: &Call, class: Node<'a>, declaration: Node<'a>) -> u64 {
        let id = declaration.id();
        if let Some(known) = self.summaries.borrow().get(&id) {
            return *known;
        }
        if let Some(known) = self.for_now(id) {
            self.cut.set(true);
            return known;
        }
        self.running.borrow_mut().push(id);
        let before = self.cut.replace(false);
        let bits = self.sum_up(call, class, declaration);
        self.running.borrow_mut().pop();
        let is_outermost = self.running.borrow().is_empty();
        self.keep(call, (id, bits), is_outermost);
        self.cut.set(before || (self.cut.get() && !is_outermost));
        bits
    }

    /// The answer for a method that is not worked out to the end yet.
    fn for_now(&self, id: usize) -> Option<u64> {
        let is_running = self.running.borrow().contains(&id) || self.running.borrow().len() >= DEEPEST;
        let passing = self.passing.borrow().get(&id).copied();
        passing.or(is_running.then_some(0))
    }

    fn sum_up(&self, call: &Call, class: Node<'a>, declaration: Node<'a>) -> u64 {
        self.built.set(self.built.get() + 1);
        let body = declaration
            .child_by_field_name("body")
            .filter(|_| self.is_fixed(call) || !self.overridden(call));
        body.map_or(0, |body| {
            let parameters = Self::parameters(class, declaration);
            let unit = Unit::build(self, &call.declaring, body, parameters, Mode::Dereferences);
            dereferenced_parameters(&unit)
        })
    }

    /// Keeps what was worked out for a method: for good, or until the outermost method is done when an answer inside
    /// was cut short.
    fn keep(&self, call: &Call, (id, bits): (usize, u64), is_outermost: bool) {
        let is_cut = self.cut.get();
        if !is_cut {
            self.settled.borrow_mut().push((call.clone(), bits));
        }
        if !is_cut || is_outermost {
            self.summaries.borrow_mut().insert(id, bits);
        } else {
            self.passing.borrow_mut().insert(id, bits);
        }
        if is_outermost && self.built.get() < MOST {
            self.passing.borrow_mut().clear();
        }
    }

    /// Whether a call always runs the method it names.
    fn is_fixed(&self, call: &Call) -> bool {
        call.method.is_static
            || call.method.is_private
            || call.method.name == "<init>"
            || call.method.flags & flag::FINAL != 0
            || self
                .context
                .resolver
                .index
                .get(&call.declaring)
                .is_some_and(|info| info.flags & flag::FINAL != 0)
    }
}

pub struct Unit<'c, 'a> {
    pub body: Node<'a>,
    pub finder: Finder<'c, 'a>,
    pub cfg: Cfg<'a>,
    /// Per block, per step.
    pub effects: Vec<Vec<Vec<Effect<'a>>>>,
    pub tests: Vec<Option<Test>>,
    /// The last resource of an empty try-with-resources: step id -> (path, try body).
    pub resource_checks: HashMap<usize, (usize, Node<'a>)>,
    /// The calls whose result is taken as possibly null.
    pub nullable_calls: HashMap<usize, String>,
    /// Calls that never return null, with the name SpotBugs gives the method.
    pub nonnull_calls: HashMap<usize, String>,
    /// The call or `new` that produces a value known not to be null, as SpotBugs' places name it: the variable
    /// holding such a value is named under that callee. Filled when reporting.
    pub producers: HashMap<usize, String>,
    /// Each assignment of a call's result to a variable: the variable, where the call ends, and the callee as
    /// `producer_label` names it. A later test of the variable is named under the latest one before it.
    pub made: Vec<(usize, usize, String)>,
    /// Calls that hand a value to a parameter the callee dereferences, keyed by the node a site points at.
    /// Filled when reporting.
    pub parameter_calls: HashMap<usize, super::handed::Passed>,
    /// The arguments handed to a parameter marked never null. A value certainly null there is
    /// `NP_NONNULL_PARAM_VIOLATION`, not one of the patterns of `parameter_calls`.
    pub marked_arguments: HashSet<usize>,
    /// The body is that of a method whose result is marked never null: what it returns is dereferenced.
    pub returns_nonnull: bool,
    /// The path each identifier or field access reads.
    pub reads: HashMap<usize, usize>,
    pub parameters: Vec<usize>,
    pub of_this: Vec<usize>,
    /// Per path: the paths that go through it.
    pub dependents: Vec<Vec<usize>>,
    pub mode: Mode,
    /// Whether locking on a value with `synchronized` dereferences it.
    pub locks: bool,
    /// Whether a dereference that a `catch` of `NullPointerException`, `RuntimeException` or `Exception` would see
    /// does not count, as `equals_rules` has it, without the `finally` and `synchronized` rules.
    pub catching: bool,
}

impl<'c, 'a> Unit<'c, 'a> {
    /// Whether the unit only works out which parameters an `equals` dereferences, with the rules measured for that.
    pub fn equals_rules(&self) -> bool {
        self.mode == Mode::Dereferences && !self.locks
    }

    pub fn build(
        shared: &Shared<'c, 'a>,
        class: &'c str,
        body: Node<'a>,
        parameters: Option<Node<'a>>,
        mode: Mode,
    ) -> Self {
        Self::build_with(shared, class, body, parameters, mode, true)
    }

    pub fn build_with(
        shared: &Shared<'c, 'a>,
        class: &'c str,
        body: Node<'a>,
        parameters: Option<Node<'a>>,
        mode: Mode,
        locks: bool,
    ) -> Self {
        let context = shared.context;
        let cfg = cfg::build_with(context.file, body, &|node| context.guards(node), true);
        let mut unit = Unit {
            body,
            finder: Finder::new(context, class),
            cfg,
            effects: Vec::new(),
            tests: Vec::new(),
            resource_checks: HashMap::new(),
            nullable_calls: HashMap::new(),
            nonnull_calls: HashMap::new(),
            producers: HashMap::new(),
            made: Vec::new(),
            parameter_calls: HashMap::new(),
            marked_arguments: HashSet::new(),
            returns_nonnull: false,
            reads: HashMap::new(),
            parameters: Vec::new(),
            of_this: Vec::new(),
            dependents: Vec::new(),
            mode,
            locks,
            catching: false,
        };
        unit.note_parameters(parameters);
        unit.returns_nonnull = mode == Mode::Report && returns_nonnull(context, class, body);
        unit.work_out(shared);
        unit.link_paths();
        unit
    }

    fn note_parameters(&mut self, parameters: Option<Node<'a>>) {
        for parameter in parameters.map_or_default(children) {
            let name = parameter.child_by_field_name("name").or_else(|| {
                children(parameter)
                    .into_iter()
                    .find(|part| part.kind() == "variable_declarator")
                    .and_then(|part| part.child_by_field_name("name"))
            });
            if let Some(name) = name.filter(|_| matches!(parameter.kind(), "formal_parameter" | "spread_parameter")) {
                let path = self.finder.local(self.finder.context.text(name));
                self.parameters.push(path);
            }
        }
    }

    /// Works out what each step does and each test tells.
    fn work_out(&mut self, shared: &Shared<'c, 'a>) {
        let mode = self.mode;
        let mut called = Vec::new();
        let mut waiting = Vec::new();
        for block in 0..self.cfg.blocks.len() {
            let found = self.of_steps(shared, block, (&mut called, &mut waiting));
            self.effects.push(found);
            let test = self.test_of(block);
            self.tests.push(test);
        }
        self.settle(shared, mode, waiting);
        if matches!(mode, Mode::Returns | Mode::Report) {
            self.note_nonnull_calls(shared, called);
        }
    }

    fn of_steps(
        &mut self,
        shared: &Shared<'c, 'a>,
        block: usize,
        (called, waiting): (&mut Vec<(usize, Call)>, &mut Vec<Handed<'a>>),
    ) -> Vec<Vec<Effect<'a>>> {
        let mut found = Vec::new();
        for (position, step) in self.cfg.blocks[block].steps.clone().into_iter().enumerate() {
            let noted = waiting.len();
            found.push(self.step(shared, step, called, waiting));
            for handed in &mut waiting[noted..] {
                (handed.block, handed.position) = (block, position);
            }
        }
        found
    }

    /// What the test at the end of a block tells.
    fn test_of(&mut self, block: usize) -> Option<Test> {
        match self.cfg.blocks[block].exit {
            Exit::Branch(test, holds, fails) if !self.materialized(holds, fails) || !self.locks => self.test(test),
            _ => None,
        }
    }

    /// Notes the calls that never return null, among those whose result matters.
    fn note_nonnull_calls(&mut self, shared: &Shared<'c, 'a>, called: Vec<(usize, Call)>) {
        let reaching = self.reaching(self.mode);
        let never: Vec<_> = called
            .into_iter()
            .filter(|(step, call)| reaching.contains(step) && shared.never_null(call))
            .collect();
        for (step, call) in never {
            if self.mode == Mode::Report {
                let label = self.producer_label(shared, &call);
                self.producers.insert(step, label);
            }
            let named = crate::java::spotbugs::idioms::called(
                shared.context,
                &call.declaring,
                &call.method.name,
                &call.method.parameters,
            );
            self.nonnull_calls.insert(step, named);
        }
    }

    /// Notes which paths belong to `this` and which start with another path.
    fn link_paths(&mut self) {
        let paths = &self.finder.all;
        self.of_this = (0..paths.len()).filter(|path| paths[*path].of_this).collect();
        self.dependents = paths
            .iter()
            .map(|path| {
                let start = format!("{}.", path.key);
                (0..paths.len())
                    .filter(|other| paths[*other].key.starts_with(&start))
                    .collect()
            })
            .collect();
    }

    fn text(&self, node: Node) -> &'c str {
        self.finder.context.text(node)
    }

    /// A test only turned into a boolean: both ways lead straight to the same place, at most pushing `0`/`1`
    /// (or `false`/`true`), as the compiled form of `x == null ? 0 : 1` does.
    fn materialized(&self, holds: usize, fails: usize) -> bool {
        let empty = |block: usize| self.cfg.blocks[block].steps.is_empty();
        let next = |block: usize| match self.cfg.blocks[block].exit {
            Exit::Jump(to) => Some(to),
            _ => None,
        };
        let bit = |block: usize| match self.cfg.blocks[block].steps.as_slice() {
            [only] => match self.text(*only) {
                "0" | "false" => Some(false),
                "1" | "true" => Some(true),
                _ => None,
            },
            _ => None,
        };
        let flag = bit(holds).is_some() && bit(fails).is_some() && bit(holds) != bit(fails);
        (flag || (empty(holds) && empty(fails))) && next(holds).is_some() && next(holds) == next(fails)
    }

    fn test(&mut self, node: Node<'a>) -> Option<Test> {
        let mut by_this = false;
        let (tested, null_holds) = match node.kind() {
            "binary_expression" => {
                let operator = node.child_by_field_name("operator")?.kind();
                let (left, right) = (
                    strip(node.child_by_field_name("left")?),
                    strip(node.child_by_field_name("right")?),
                );
                let condition = parent(node)
                    .filter(|above| above.kind() == "parenthesized_expression")
                    .and_then(parent);
                let guard =
                    !self.locks && operator == "==" && condition.is_some_and(|above| above.kind() == "if_statement");
                let (other, null) = match (left.kind(), right.kind()) {
                    ("null_literal", _) => (right, true),
                    (_, "null_literal") => (left, true),
                    ("this", _) if guard => (right, false),
                    (_, "this") if guard => (left, false),
                    _ => return None,
                };
                by_this = !null;
                match operator {
                    "==" => (other, Some(null)),
                    "!=" => (other, Some(!null)),
                    _ => return None,
                }
            }
            "instanceof_expression" => (strip(node.child_by_field_name("left")?), None),
            "method_invocation" => {
                let name = self.text(node.child_by_field_name("name")?);
                let owner = node.child_by_field_name("object").map(|object| self.text(object));
                let listed = arguments(node);
                if !matches!(owner, Some("Objects" | "java.util.Objects"))
                    || listed.len() != 1
                    || !matches!(name, "isNull" | "nonNull")
                {
                    return None;
                }
                (strip(listed[0]), Some(name == "isNull"))
            }
            _ => return None,
        };
        let tested = if tested.kind() == "assignment_expression" {
            tested.child_by_field_name("left")?
        } else {
            tested
        };
        let path = self.finder.of(tested)?;
        let compared = node.kind() == "binary_expression" && !by_this;
        let binds = if node.kind() == "instanceof_expression" {
            self.narrowed_bindings(node)
        } else {
            Vec::new()
        };
        (!self.finder.all[path].volatile).then_some(Test {
            path,
            compared,
            null_holds,
            node: node.id(),
            at: node.start_byte(),
            binds,
        })
    }

    /// The paths of the variables a record pattern binds with a type narrower than its component's: javac checks
    /// the component's value with `instanceof`, so a variable that holds one is never null.
    fn narrowed_bindings(&mut self, test: Node<'a>) -> Vec<(usize, Option<String>)> {
        let mut names = Vec::new();
        crate::engine::source::walk(test, |part| {
            if part.kind() != "record_pattern_component" {
                return;
            }
            let resolver = self.finder.context.resolver;
            let parts: Vec<Node> = named_children(part)
                .into_iter()
                .filter(|inner| !inner.kind().ends_with("comment"))
                .collect();
            let [written, name] = parts.as_slice() else { return };
            let narrowed = match (
                self.text(*written),
                resolver.record_component(part),
                resolver.type_node(*written),
            ) {
                ("var", _, _) => false,
                (_, Some(component), Some(own)) => {
                    component.erased() != own.erased() && !matches!(own, Type::Primitive(_))
                }
                _ => false,
            };
            if narrowed {
                let accessor = resolver.record_accessor(part).map(|(owner, read)| {
                    crate::java::spotbugs::idioms::called(self.finder.context, &owner, &read, &[])
                });
                names.push((self.text(*name).to_string(), accessor));
            }
        });
        names
            .into_iter()
            .map(|(name, accessor)| (self.finder.local(&name), accessor))
            .collect()
    }

    fn instance_access(&self, access: Node<'a>) -> bool {
        match self.finder.accessed(access) {
            Some((_, _, fixed)) => !fixed,
            None => access.child_by_field_name("object").is_some_and(|object| {
                !matches!(self.finder.context.resolver.receiver(object), Some(Receiver::Static(_)))
            }),
        }
    }

    fn sources(&mut self, value: Node<'a>, found: &mut Vec<usize>) {
        let value = strip(value);
        if value.kind() == "ternary_expression" {
            for arm in ["consequence", "alternative"] {
                if let Some(arm) = value.child_by_field_name(arm) {
                    self.sources(arm, found);
                }
            }
        } else {
            found.extend(self.finder.of(value));
        }
    }

    fn assign(&mut self, to: usize, from: Option<Node<'a>>) -> Effect<'a> {
        let mut sources = Vec::new();
        if let Some(from) = from {
            self.sources(from, &mut sources);
        }
        Effect::Assign { to, from, sources }
    }

    fn deref(&mut self, of: Node<'a>, at: Node<'a>, how: How) -> Effect<'a> {
        Effect::Deref {
            of,
            path: self.finder.of(of),
            at,
            how,
        }
    }

    /// Notes a call whose callee may dereference what it is handed; what it dereferences is worked out once the
    /// whole body is read, and only for calls handed a value that matters.
    fn passed(call: &Call, step: Node<'a>, at: Node<'a>, found: &[Effect<'a>], waiting: &mut Vec<Handed<'a>>) {
        waiting.push(Handed {
            block: 0,
            position: 0,
            index: found.len(),
            call: call.clone(),
            step,
            at,
        });
    }

    /// Whether an argument can hold a value that matters: one that may be null, or, for the dereferences of a
    /// body's parameters, one that came from a parameter.
    fn matters(&mut self, argument: Node<'a>, wanted: &HashSet<usize>, nulls: bool) -> bool {
        if self.finder.of(argument).is_some_and(|path| wanted.contains(&path)) {
            return true;
        }
        if !nulls {
            return false;
        }
        let mut found = false;
        crate::engine::source::walk(argument, |node| {
            found |= node.kind() == "null_literal" || self.nullable_calls.contains_key(&node.id());
        });
        found || self.reads_any(argument, wanted)
    }

    fn reads_any(&self, node: Node<'a>, wanted: &HashSet<usize>) -> bool {
        let mut found = false;
        crate::engine::source::walk(node, |part| {
            found |= self.reads.get(&part.id()).is_some_and(|path| wanted.contains(path));
        });
        found
    }

    /// The paths whose value matters: for reporting, those that may hold null (fields taken as possibly null,
    /// paths tested for null, and what is stored from `null`, a possibly null result or such a path); for the
    /// dereferences of a body's parameters, the parameters and what is stored from them.
    fn wanted(&self, mode: Mode) -> HashSet<usize> {
        let mut wanted: HashSet<usize> = if mode == Mode::Dereferences {
            self.parameters.iter().copied().collect()
        } else {
            let mut start: HashSet<usize> = (0..self.finder.all.len())
                .filter(|path| self.finder.all[*path].checked || self.finder.all[*path].null_constant)
                .collect();
            start.extend(self.tests.iter().flatten().map(|test| test.path));
            start.extend(
                self.effects
                    .iter()
                    .flatten()
                    .flatten()
                    .filter_map(|effect| match effect {
                        Effect::MayBeNull(path) => Some(*path),
                        _ => None,
                    }),
            );
            start
        };
        let nulls = mode != Mode::Dereferences;
        let mut grown = true;
        while grown {
            grown = false;
            for effect in self.effects.iter().flatten().flatten() {
                let Effect::Assign { to, from, sources } = effect else {
                    continue;
                };
                if wanted.contains(to) {
                    continue;
                }
                let mut hit = sources.iter().any(|source| wanted.contains(source));
                if let Some(from) = from.filter(|_| nulls && !hit) {
                    crate::engine::source::walk(from, |node| {
                        hit |= node.kind() == "null_literal" || self.nullable_calls.contains_key(&node.id());
                    });
                }
                if hit {
                    wanted.insert(*to);
                    grown = true;
                }
            }
        }
        wanted
    }

    /// Works out what the noted callees dereference, for the calls handed a value that matters.
    fn settle(&mut self, shared: &Shared<'c, 'a>, mode: Mode, waiting: Vec<Handed<'a>>) {
        let wanted = self.wanted(mode);
        let nulls = mode != Mode::Dereferences;
        for handed in waiting.into_iter().rev() {
            let listed = arguments(handed.step);
            let any = mode == Mode::Returns || listed.iter().any(|argument| self.matters(*argument, &wanted, nulls));
            if !any {
                continue;
            }
            let marked = shared.nonnull_parameters(&handed.call);
            let bits = shared.summary(&handed.call) | marked;
            // SpotBugs reports nothing for a default method of an interface, whoever calls it.
            let default = !handed.call.method.is_static
                && !handed.call.method.is_abstract
                && shared
                    .context
                    .resolver
                    .index
                    .get(&handed.call.declaring)
                    .is_some_and(|info| info.is_interface);
            if mode == Mode::Report && bits != 0 && !default {
                let call = &handed.call;
                let on_super = handed
                    .step
                    .child_by_field_name("object")
                    .is_some_and(|object| strip(object).kind() == "super")
                    || crate::engine::source::children(handed.step)
                        .iter()
                        .any(|child| child.kind() == "super");
                let fixed = call.method.is_static || call.method.is_private || call.method.name == "<init>" || on_super;
                let pattern = if fixed { super::NONVIRTUAL } else { super::ALL_TARGETS };
                let placed = super::handed::declared(shared.context, call, handed.step);
                let callee = self.shortened(shared, &super::handed::named(shared.context, call, &placed));
                let shown = self.shortened(shared, &placed);
                let inherited = super::handed::inherited_on_this(handed.step, call);
                let on_static = call.method.is_static;
                let passed = super::handed::Passed {
                    certain: pattern,
                    callee,
                    placed,
                    shown,
                    inherited,
                    on_static,
                };
                self.parameter_calls.insert(handed.at.id(), passed);
            }
            let mut inserted = Vec::new();
            for (position, argument) in listed.into_iter().enumerate().take(64) {
                if bits & (1 << position) != 0 {
                    inserted.push(self.deref(argument, handed.at, How::Parameter));
                }
                if marked & (1 << position) != 0 {
                    self.marked_arguments.insert(argument.id());
                }
            }
            let effects = &mut self.effects[handed.block][handed.position];
            for (offset, effect) in inserted.into_iter().enumerate() {
                effects.insert(handed.index + offset, effect);
            }
        }
    }

    /// The callee as SpotBugs' places name it: the class the call is made on (not the one that declares the method).
    fn callee_label(shared: &Shared<'c, 'a>, call: &Call) -> String {
        let context = shared.context;
        let index = context.resolver.index;
        let on = match &call.receiver {
            Type::Class(name, _) if call.method.name != "<init>" => {
                let name = name.split('&').next().unwrap_or(name);
                if index.is_subtype(name, &call.declaring) {
                    name.to_string()
                } else {
                    call.declaring.clone()
                }
            }
            _ => call.declaring.clone(),
        };
        crate::java::spotbugs::idioms::called(context, &on, &call.method.name, &call.method.parameters)
    }

    /// Notes a variable assigned the result of a call, for the place of a later test of it.
    fn note_made(&mut self, shared: &Shared<'c, 'a>, to: usize, from: Option<Node<'a>>) {
        let Some(call) = from.map(strip).filter(|from| from.kind() == "method_invocation") else {
            return;
        };
        if self.mode != Mode::Report {
            return;
        }
        if let Some(resolved) = self.finder.context.resolver.resolve_call(call) {
            let label = self.producer_label(shared, &resolved);
            self.made.push((to, call.end_byte(), label));
        }
    }

    /// The callee a variable holding a call's result is named under: `callee_label`, except that a method every
    /// object has (`toString`) called on an interface is named on `Object`.
    fn producer_label(&self, shared: &Shared<'c, 'a>, call: &Call) -> String {
        let context = shared.context;
        let interface = matches!(
            &call.receiver,
            Type::Class(name, _)
                if context
                    .resolver
                    .index
                    .get(name.split('&').next().unwrap_or(name))
                    .is_some_and(|info| info.is_interface)
        );
        if interface && call.declaring == "java.lang.Object" {
            return crate::java::spotbugs::idioms::called(
                context,
                &call.declaring,
                &call.method.name,
                &call.method.parameters,
            );
        }
        Self::callee_label(shared, call)
    }

    /// A method as SpotBugs names it in a message: without the package of the class the body belongs to when the
    /// method's class is right in it, and without that class itself for its own methods.
    fn shortened(&self, shared: &Shared<'c, 'a>, label: &str) -> String {
        let context = shared.context;
        let own = crate::java::spotbugs::names::binary(context, self.finder.class);
        let package = crate::java::spotbugs::names::package_of(&own);
        let (new, rest) = match label.strip_prefix("new ") {
            Some(rest) => ("new ", rest),
            None => ("", label),
        };
        let rest = rest.strip_prefix(&format!("{own}.")).unwrap_or(rest);
        // The package is dropped only for a class right in it, not for one in a package below it.
        let class = |rest: &str| {
            let head = rest.split('(').next().unwrap_or_default();
            if new.is_empty() {
                head.rsplit_once('.').map_or("", |(class, _)| class).to_string()
            } else {
                head.to_string()
            }
        };
        let shorter = rest
            .strip_prefix(&format!("{package}."))
            .filter(|shorter| !package.is_empty() && !class(shorter).contains('.'));
        format!("{new}{}", shorter.unwrap_or(rest))
    }

    /// The expressions whose value an expression is: both arms of `?:`, the value of an assignment.
    fn heads(node: Node<'a>, found: &mut Vec<Node<'a>>) {
        let node = strip(node);
        match node.kind() {
            "ternary_expression" => {
                for arm in ["consequence", "alternative"] {
                    if let Some(arm) = node.child_by_field_name(arm) {
                        Self::heads(arm, found);
                    }
                }
            }
            "assignment_expression" => match node.child_by_field_name("right") {
                Some(right) => Self::heads(right, found),
                None => found.push(node),
            },
            _ => found.push(node),
        }
    }

    /// The calls whose result can reach what matters: for reporting, a test for null; for what a body returns,
    /// a `return`. Only for these is it worked out whether the callee never returns null.
    fn reaching(&mut self, mode: Mode) -> HashSet<usize> {
        let heads = if mode == Mode::Returns {
            self.returned()
        } else {
            Vec::new()
        };
        let mut wanted: HashSet<usize> = heads.iter().filter_map(|head| self.finder.of(*head)).collect();
        wanted.extend(
            self.tests
                .iter()
                .flatten()
                .filter(|test| test.null_holds.is_some())
                .map(|test| test.path),
        );
        let mut reaching = compared_calls(self.body);
        reaching.extend(
            heads
                .iter()
                .filter(|head| head.kind() == "method_invocation")
                .map(Node::id),
        );
        let mut grown = true;
        while grown {
            grown = false;
            for effect in self.effects.iter().flatten().flatten() {
                let Effect::Assign {
                    to,
                    from: Some(from),
                    sources,
                } = effect
                else {
                    continue;
                };
                if !wanted.contains(to) {
                    continue;
                }
                for source in sources {
                    grown |= wanted.insert(*source);
                }
                let mut found = Vec::new();
                Self::heads(*from, &mut found);
                for head in found.into_iter().filter(|head| head.kind() == "method_invocation") {
                    grown |= reaching.insert(head.id());
                }
            }
        }
        reaching
    }

    /// The heads of the values the body returns.
    fn returned(&self) -> Vec<Node<'a>> {
        let mut heads = Vec::new();
        let mut pending = vec![self.body];
        while let Some(node) = pending.pop() {
            let mut parts = children(node);
            parts.retain(|part| !matches!(part.kind(), "lambda_expression" | "class_body"));
            let (returns, others): (Vec<_>, Vec<_>) =
                parts.into_iter().partition(|part| part.kind() == "return_statement");
            let value = |given: Node<'a>| {
                let mut inside = children(given).into_iter();
                inside.find(|inner| inner.is_named() && !inner.kind().ends_with("comment"))
            };
            for value in returns.into_iter().filter_map(value) {
                Self::heads(value, &mut heads);
            }
            pending.extend(others);
        }
        heads
    }

    fn step(
        &mut self,
        shared: &Shared<'c, 'a>,
        step: Node<'a>,
        called: &mut Vec<(usize, Call)>,
        waiting: &mut Vec<Handed<'a>>,
    ) -> Vec<Effect<'a>> {
        let mut found = match step.kind() {
            "lambda_expression" | "method_reference" => self.captured(step),
            "method_invocation" => self.invoked(shared, step, (called, waiting)),
            "object_creation_expression" | "enum_constant" | "explicit_constructor_invocation" => {
                self.constructed(shared, step, waiting)
            }
            "field_access" | "identifier" => self.read(step),
            "array_access" => {
                let array = step.child_by_field_name("array");
                array
                    .map(|array| self.deref(array, step, How::Other))
                    .into_iter()
                    .collect()
            }
            "assignment_expression" => self.assigned(shared, step),
            "variable_declarator" | "resource" | "enhanced_for_statement" | "catch_formal_parameter" => {
                let declared = self.declared(shared, step);
                declared.into_iter().collect()
            }
            "update_expression" => {
                let operand = named_children(step).into_iter().next();
                let to = operand.and_then(|operand| self.finder.of(operand));
                to.map(|to| self.assign(to, None)).into_iter().collect()
            }
            "return_statement" if self.returns_nonnull => {
                let value = first_code_child(step);
                value
                    .map(|value| self.deref(value, step, How::Return))
                    .into_iter()
                    .collect()
            }
            "throw_statement" => {
                let thrown = first_code_child(step);
                thrown
                    .map(|thrown| self.deref(thrown, thrown, How::Other))
                    .into_iter()
                    .collect()
            }
            "assert_statement" => self.asserted(step),
            "binary_expression" => {
                let path = self.loop_or_null_test(step);
                path.map(Effect::MayBeNull).into_iter().collect()
            }
            _ => Vec::new(),
        };
        let is_synchronized = parent(step).is_some_and(|above| above.kind() == "synchronized_statement");
        if !self.locks && is_synchronized && step.kind() == "parenthesized_expression" {
            let lock = self.finder.of(strip(step));
            found.extend(lock.map(|path| Effect::Checked(path, Check::Locked)));
        }
        if self.consumed(step) {
            found.push(self.deref(step, step, How::Other));
            if is_synchronized {
                found.push(Effect::Invalidate(Forget::Everything));
            }
        }
        found
    }

    /// What a function written here may change later: the variables and fields it captures.
    fn captured(&mut self, function: Node<'a>) -> Vec<Effect<'a>> {
        let captured = forget::captured(self.finder.context, function, self.finder.class);
        let forgotten = captured.into_iter().filter_map(|captured| match captured {
            forget::Captured::Own => Some(Forget::Own),
            forget::Captured::Value(node) => self.finder.of(node).map(Forget::Value),
        });
        forgotten.map(Effect::Invalidate).collect()
    }

    fn invoked(
        &mut self,
        shared: &Shared<'c, 'a>,
        step: Node<'a>,
        (called, waiting): (&mut Vec<(usize, Call)>, &mut Vec<Handed<'a>>),
    ) -> Vec<Effect<'a>> {
        let call = self.finder.context.resolver.resolve_call(step);
        let name = step.child_by_field_name("name").unwrap_or(step);
        let is_static = call.as_ref().is_some_and(|call| call.method.is_static);
        let object = self.instance(step).filter(|_| !is_static);
        let mut found = Vec::new();
        found.extend(object.map(|object| self.deref(object, name, How::Call)));
        let listed = arguments(step);
        if let Some(call) = &call {
            if call.declaring == "java.util.Objects" && call.method.name == "requireNonNull" {
                found.extend(listed.first().and_then(|first| self.required(*first, name)));
            } else {
                Self::passed(call, step, name, &found, waiting);
            }
            called.extend(self.note_call(shared, step, call));
        }
        let changed = self.changed_by(step, call.as_ref(), &listed).into_iter();
        found.extend(changed.map(Effect::Invalidate));
        found
    }

    /// What the call is made on, unless that is a class.
    fn instance(&self, step: Node<'a>) -> Option<Node<'a>> {
        let resolver = self.finder.context.resolver;
        let is_value = |object: &Node| !matches!(resolver.receiver(*object), Some(Receiver::Static(_)));
        step.child_by_field_name("object").filter(is_value)
    }

    /// Notes a call that may give null, or gives it back to be looked at later.
    fn note_call(&mut self, shared: &Shared<'c, 'a>, step: Node<'a>, call: &Call) -> Option<(usize, Call)> {
        if !shared.marked(call) {
            return Some((step.id(), call.clone()));
        }
        let label = Self::callee_label(shared, call);
        self.nullable_calls.insert(step.id(), label);
        None
    }

    /// What `requireNonNull` does with its first argument.
    fn required(&mut self, first: Node<'a>, name: Node<'a>) -> Option<Effect<'a>> {
        if self.mode == Mode::Dereferences {
            return Some(self.deref(first, name, How::Parameter));
        }
        let path = self.finder.of(first)?;
        Some(Effect::Checked(path, Check::Required))
    }

    /// What the call may have changed: its receiver, the arguments it was given and static fields.
    fn changed_by(&mut self, step: Node<'a>, call: Option<&Call>, listed: &[Node<'a>]) -> Vec<Forget> {
        let context = self.finder.context;
        let is_static = call.is_some_and(|call| call.method.is_static);
        let mut changed = Vec::new();
        if !forget::keeps(context, call) {
            let object = step.child_by_field_name("object");
            changed.extend(self.receiver_changed(object, is_static));
            changed.extend(listed.iter().filter_map(|argument| match strip(*argument).kind() {
                "this" => Some(Forget::Own),
                _ => self.finder.of(*argument).map(Forget::Value),
            }));
        }
        if is_static || call.is_some_and(|call| forget::boxes(context, call, listed)) {
            changed.push(Forget::Statics);
        }
        let stored = call.map_or_default(|call| forget::stores(context, call));
        if !stored.is_empty() {
            changed.push(Forget::Stores(stored));
        }
        changed
    }

    fn receiver_changed(&mut self, object: Option<Node<'a>>, is_static: bool) -> Option<Forget> {
        let Some(object) = object else {
            return (!is_static).then_some(Forget::Own);
        };
        let is_own = matches!(strip(object).kind(), "this" | "super")
            || forget::outer_this(self.finder.context, object, self.finder.class);
        if is_own {
            return Some(Forget::Own);
        }
        if is_static {
            return None;
        }
        self.finder.of(object).map(Forget::Value)
    }

    fn constructed(
        &mut self,
        shared: &Shared<'c, 'a>,
        step: Node<'a>,
        waiting: &mut Vec<Handed<'a>>,
    ) -> Vec<Effect<'a>> {
        if let Some((call, _)) = self.finder.context.resolver.call_formals(step) {
            Self::passed(&call, step, step, &[], waiting);
            if self.mode == Mode::Report && step.kind() == "object_creation_expression" {
                let label = self.producer_label(shared, &call);
                self.producers.insert(step.id(), label);
            }
        }
        if step.kind() == "explicit_constructor_invocation" {
            return vec![Effect::Invalidate(Forget::Own)];
        }
        Vec::new()
    }

    /// A variable or field that is read.
    fn read(&mut self, step: Node<'a>) -> Vec<Effect<'a>> {
        let object = step.child_by_field_name("object");
        let object = object.filter(|_| step.kind() == "field_access" && self.instance_access(step));
        let found = object.map(|object| self.deref(object, step, How::Other));
        if let Some(path) = self.finder.of(step) {
            self.reads.insert(step.id(), path);
            let resource =
                parent(step).filter(|above| above.kind() == "resource" && above.child_by_field_name("value").is_none());
            if let Some(body) = resource.and_then(empty_try_resource) {
                self.resource_checks.insert(step.id(), (path, body));
            }
        }
        found.into_iter().collect()
    }

    fn assigned(&mut self, shared: &Shared<'c, 'a>, step: Node<'a>) -> Vec<Effect<'a>> {
        let mut found = Vec::new();
        let Some(left) = step.child_by_field_name("left") else {
            return found;
        };
        let object = left.child_by_field_name("object");
        if let Some(object) = object.filter(|_| left.kind() == "field_access" && self.instance_access(left)) {
            found.push(self.deref(object, left, How::Other));
        }
        if let Some(to) = self.finder.of(left) {
            let operator = step.child_by_field_name("operator");
            let is_plain = operator.is_some_and(|operator| operator.kind() == "=");
            let from = step.child_by_field_name("right").filter(|_| is_plain);
            found.push(self.assign(to, from));
            self.note_made(shared, to, from);
        }
        found
    }

    fn declared(&mut self, shared: &Shared<'c, 'a>, step: Node<'a>) -> Option<Effect<'a>> {
        let name = step.child_by_field_name("name").or_else(|| {
            let mut parts = children(step).into_iter();
            let declarator = parts.find(|part| part.kind() == "variable_declarator");
            declarator.and_then(|part| part.child_by_field_name("name"))
        });
        let name = name.filter(|name| name.kind() == "identifier")?;
        let to = self.finder.local(self.text(name));
        let from = step
            .child_by_field_name("value")
            .filter(|_| step.kind() != "enhanced_for_statement");
        let effect = self.assign(to, from);
        self.note_made(shared, to, from);
        let resource = Some(step).filter(|step| step.kind() == "resource");
        if let Some(body) = resource.and_then(empty_try_resource) {
            self.resource_checks.insert(step.id(), (to, body));
        }
        Some(effect)
    }

    fn asserted(&mut self, step: Node<'a>) -> Vec<Effect<'a>> {
        let mut implied = Vec::new();
        if let Some(condition) = first_code_child(step) {
            Self::implied(condition, &mut implied);
        }
        let mut tested = Vec::new();
        crate::engine::source::walk(step, |part| {
            if part.kind() == "binary_expression" && children(part).iter().any(|side| side.kind() == "null_literal") {
                tested.extend(named_children(part));
            }
        });
        let checked = tested.into_iter().filter_map(|side| {
            let is_implied = implied.contains(&side.id());
            let check = if is_implied { Check::Implied } else { Check::Compared };
            self.finder.of(side).map(|path| Effect::Checked(path, check))
        });
        std::iter::once(Effect::Asserted).chain(checked).collect()
    }

    /// A `x == null` (or `null == x`) comparison inside a non-short-circuit `|` in a loop condition
    /// (`while`, `for`, `do`): SpotBugs reports `NP_NULL_ON_SOME_PATH` if `x` is dereferenced afterwards.
    fn loop_or_null_test(&mut self, node: Node<'a>) -> Option<usize> {
        if node.child_by_field_name("operator")?.kind() != "==" {
            return None;
        }
        let (left, right) = (
            strip(node.child_by_field_name("left")?),
            strip(node.child_by_field_name("right")?),
        );
        let other = match (left.kind(), right.kind()) {
            ("null_literal", _) => right,
            (_, "null_literal") => left,
            _ => return None,
        };
        if !in_loop_non_short_circuit_or(node) {
            return None;
        }
        let tested = if other.kind() == "assignment_expression" {
            other.child_by_field_name("left")?
        } else {
            other
        };
        let path = self.finder.of(tested)?;
        (!self.finder.all[path].volatile).then_some(path)
    }

    /// The values an `assert` condition holds only when they are not null: `x != null`, also inside `&&`.
    fn implied(condition: Node<'a>, out: &mut Vec<usize>) {
        let condition = strip(condition);
        if condition.kind() != "binary_expression" {
            return;
        }
        let operator = condition
            .child_by_field_name("operator")
            .map_or("", |operator| operator.kind());
        let (Some(left), Some(right)) = (
            condition.child_by_field_name("left"),
            condition.child_by_field_name("right"),
        ) else {
            return;
        };
        match operator {
            "&&" => {
                Self::implied(left, out);
                Self::implied(right, out);
            }
            "!=" if strip(right).kind() == "null_literal" => out.push(left.id()),
            "!=" if strip(left).kind() == "null_literal" => out.push(right.id()),
            _ => {}
        }
    }

    fn boxed(&self, node: Node<'a>) -> bool {
        matches!(strip(node).kind(), "identifier" | "field_access" | "method_invocation")
            && matches!(
                self.finder.context.resolver.type_of(node),
                Some(Type::Class(name, _)) if BOXES.contains(&name.as_str())
            )
    }

    fn primitive(&self, node: Node<'a>) -> bool {
        !matches!(
            self.finder.context.resolver.type_of(node),
            Some(Type::Class(..) | Type::Array(_))
        )
    }

    /// Whether the value of the node is dereferenced by where it stands: iterated, locked on, switched on or unboxed.
    fn consumed(&self, node: Node<'a>) -> bool {
        let Some(above) = parent(node) else {
            return false;
        };
        let field = |name: &str| above.child_by_field_name(name) == Some(node);
        match above.kind() {
            "enhanced_for_statement" => field("value"),
            "synchronized_statement" => self.locks && node.kind() == "parenthesized_expression",
            "switch_expression" => field("condition") && !self.primitive(node),
            "binary_expression" => {
                let operator = above
                    .child_by_field_name("operator")
                    .map_or("", |operator| operator.kind());
                let other = if field("left") {
                    above.child_by_field_name("right")
                } else {
                    above.child_by_field_name("left")
                };
                match operator {
                    "==" | "!=" => {
                        other.is_some_and(|other| strip(other).kind() != "null_literal" && self.primitive(other))
                            && self.boxed(node)
                    }
                    "+" => {
                        self.boxed(node)
                            && !matches!(
                                self.finder.context.resolver.type_of(above),
                                Some(Type::Class(name, _)) if name == "java.lang.String"
                            )
                    }
                    _ => self.boxed(node),
                }
            }
            "unary_expression" | "update_expression" => self.boxed(node),
            "parenthesized_expression" => {
                let around = parent(above).map_or("", |around| around.kind());
                matches!(around, "if_statement" | "while_statement" | "do_statement") && self.boxed(node)
            }
            "ternary_expression" => field("condition") && self.boxed(node),
            "variable_declarator" => {
                let declared = parent(above).and_then(|declaration| declaration.child_by_field_name("type"));
                field("value")
                    && declared.is_some_and(|declared| PRIMITIVES.contains(&declared.kind()))
                    && self.boxed(node)
            }
            "assignment_expression" => {
                let plain = above
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "=");
                let target = above.child_by_field_name("left");
                field("right") && (!plain || target.is_some_and(|target| self.primitive(target))) && self.boxed(node)
            }
            "return_statement" => {
                let mut current = parent(above);
                while let Some(at) = current {
                    match at.kind() {
                        "method_declaration" => {
                            return at
                                .child_by_field_name("type")
                                .is_some_and(|declared| PRIMITIVES.contains(&declared.kind()))
                                && self.boxed(node);
                        }
                        "lambda_expression" | "class_body" => return false,
                        _ => current = parent(at),
                    }
                }
                false
            }
            "array_access" => field("index") && self.boxed(node),
            _ => false,
        }
    }
}

/// Whether `node` sits inside a non-short-circuit `|` expression in the condition of a `while`, `for` or `do` loop.
fn in_loop_non_short_circuit_or(node: Node) -> bool {
    let mut seen_or = false;
    let mut current = node;
    while let Some(above) = parent(current) {
        match above.kind() {
            "parenthesized_expression" | "unary_expression" => {}
            "binary_expression" => {
                let operator = above.child_by_field_name("operator").map(|operator| operator.kind());
                if operator == Some("|") {
                    seen_or = true;
                } else if !matches!(operator, Some("&&" | "||" | "&" | "^")) {
                    return false;
                }
            }
            "while_statement" | "for_statement" | "do_statement" => {
                return seen_or && above.child_by_field_name("condition") == Some(current);
            }
            _ => return false,
        }
        current = above;
    }
    false
}

/// Whether a body is that of a method whose result SpotBugs takes as never null by its marks.
fn returns_nonnull(context: &Context, class: &str, body: Node) -> bool {
    let Some(declaration) = parent(body).filter(|above| above.kind() == "method_declaration") else {
        return false;
    };
    let Some(name) = declaration.child_by_field_name("name").map(|name| context.text(name)) else {
        return false;
    };
    let resolver = context.resolver;
    let parameters = resolver.parameters(declaration.child_by_field_name("parameters")).0;
    let index = resolver.index;
    index
        .get(class)
        .and_then(|info| {
            info.methods
                .iter()
                .find(|method| method.name == name && method.parameters == parameters)
        })
        .is_some_and(|method| marks::nonnull_result(index, class, method))
}

/// The calls whose result the body compares with `null`.
fn compared_calls(body: Node) -> HashSet<usize> {
    let mut found = HashSet::new();
    crate::engine::source::walk(body, |node| {
        let sides = [node.child_by_field_name("left"), node.child_by_field_name("right")].map(|side| side.map(strip));
        if let ("binary_expression", [Some(left), Some(right)]) = (node.kind(), sides) {
            let call = if left.kind() == "null_literal" { right } else { left };
            if (left.kind() == "null_literal") != (right.kind() == "null_literal") && call.kind() == "method_invocation"
            {
                found.insert(call.id());
            }
        }
    });
    found
}

/// The parameters of a method that a body dereferences, a bit for each.
pub(super) fn dereferenced_parameters(unit: &Unit) -> u64 {
    let (entry, _) = super::must::run(unit);
    unit.parameters
        .iter()
        .enumerate()
        .take(64)
        .filter(|(_, path)| super::must::has(&entry[0], **path))
        .fold(0, |bits, (position, _)| bits | 1 << position)
}

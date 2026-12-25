//! The `nitpicker:` XPath functions: the Java context facts of `java/context` asked of the PMD tree of one file.
//! Each is a yes-or-no question, so a ruleset handed to PMD, which has no such functions, can read every call as
//! `false()`, as if no fact were known (`languages/java/builds/rulesets/engine/safe/pmd-safe.mts`).
use super::eval::{Focus, Machine};
use super::value::{Item, Seq};
use crate::java::context::Moment;
use crate::java::context::lifecycle::{self, Declared};
use crate::java::pmd::tree::{ROOT, Value};
use crate::java::types::model::Type;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

mod bean_inits;
mod leaving;
mod lock_sections;
mod locks;
mod polling;
mod role;
mod spring;

/// The code that runs as one piece: a method, constructor, initializer or field initializer.
#[derive(Clone, Default, PartialEq)]
struct Unit {
    moments: BTreeSet<Moment>,
    /// Runs once per instance (a constructor, an instance initializer or field initializer, or a helper only they call).
    per_instance: bool,
    /// Runs once, when the class is loaded (a static initializer or static field initializer, or a helper only they call).
    class_init: bool,
}

/// The units of one file, by the node that declares each.
#[derive(Default)]
pub struct FileContext {
    units: HashMap<u32, Unit>,
}

/// Calls that run a lambda handed to them before they return, so the lambda runs when its caller does.
const RUNS_NOW: &[&str] = &[
    "forEach",
    "forEachOrdered",
    "computeIfAbsent",
    "computeIfPresent",
    "compute",
    "merge",
    "replaceAll",
    "removeIf",
    "collect",
    "sort",
    "ifPresent",
    "ifPresentOrElse",
    "orElseGet",
    "orElseThrow",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "reduce",
    "max",
    "min",
];

/// Stream steps that run a lambda only once a terminal call of the same chain pulls the items through.
const RUNS_WITH_CHAIN: &[&str] = &[
    "map",
    "mapToInt",
    "mapToLong",
    "mapToObj",
    "filter",
    "flatMap",
    "peek",
    "sorted",
    "takeWhile",
    "dropWhile",
];

/// The terminal stream calls that pull the items of their chain through before they return.
const TERMINALS: &[&str] = &[
    "forEach",
    "forEachOrdered",
    "collect",
    "toList",
    "toArray",
    "reduce",
    "count",
    "sum",
    "average",
    "min",
    "max",
    "anyMatch",
    "allMatch",
    "noneMatch",
    "findFirst",
    "findAny",
];

/// Calls on a collection or map that change it.
const MUTATORS: &[&str] = &[
    "add",
    "addAll",
    "put",
    "putAll",
    "putIfAbsent",
    "remove",
    "removeIf",
    "removeAll",
    "retainAll",
    "clear",
    "merge",
    "compute",
    "computeIfAbsent",
    "computeIfPresent",
    "replace",
    "replaceAll",
    "offer",
    "offerFirst",
    "offerLast",
    "push",
    "pop",
    "poll",
    "pollFirst",
    "pollLast",
    "addFirst",
    "addLast",
    "removeFirst",
    "removeLast",
    "set",
    "sort",
];

/// Calls on a collection or map that only read it and hand out nothing that could change it.
const READERS: &[&str] = &[
    "get",
    "getOrDefault",
    "contains",
    "containsKey",
    "containsValue",
    "containsAll",
    "isEmpty",
    "size",
    "stream",
    "forEach",
    "equals",
    "hashCode",
    "toString",
    "indexOf",
    "lastIndexOf",
    "peek",
    "peekFirst",
    "peekLast",
    "element",
    "first",
    "last",
    "getFirst",
    "getLast",
    "firstKey",
    "lastKey",
    "ceiling",
    "floor",
    "higher",
    "lower",
];

impl<'a, 't> Machine<'a, 't> {
    fn text_of(&self, id: u32, key: &str) -> Option<Arc<str>> {
        match self.tree.attribute(self.file, id, key) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    fn flag_of(&self, id: u32, key: &str) -> bool {
        matches!(self.tree.attribute(self.file, id, key), Some(Value::Flag(true)))
    }

    fn kids_named(&self, id: u32, name: &str) -> Vec<u32> {
        self.tree.nodes[id as usize]
            .children
            .iter()
            .copied()
            .filter(|kid| self.tree.nodes[*kid as usize].name == name)
            .collect()
    }

    fn name(&self, id: u32) -> &'static str {
        self.tree.nodes[id as usize].name
    }

    fn parent(&self, id: u32) -> u32 {
        self.tree.nodes[id as usize].parent
    }

    fn below(&self, id: u32) -> impl Iterator<Item = u32> + '_ {
        id + 1..=self.tree.last[id as usize]
    }

    fn class_name(&self, kind: Option<Type>) -> Option<String> {
        match kind {
            Some(Type::Class(name, _)) => Some(name),
            _ => None,
        }
    }

    /// An annotation's full name with the annotations its type carries, two levels deep.
    fn annotation_names(&self, annotation: u32) -> Vec<String> {
        self.class_name(self.node_type(annotation))
            .map_or_else(Vec::new, |name| self.with_carried(name))
    }

    fn with_carried(&self, name: String) -> Vec<String> {
        let mut found = vec![name];
        let mut at = 0;
        while at < found.len() && found.len() < 16 {
            if let Some(info) = self.resolver.index.get(&found[at]) {
                for meta in &info.class_annotations {
                    if !found.contains(meta) && !meta.starts_with("java.lang.annotation.") {
                        found.push(meta.clone());
                    }
                }
            }
            at += 1;
        }
        found
    }

    fn annotations_on(&self, id: u32) -> Vec<Vec<String>> {
        self.declared_annotations(id)
            .into_iter()
            .map(|annotation| self.annotation_names(annotation))
            .collect()
    }

    /// The class, enum or record that a class body belongs to.
    fn owner_of(&self, body: u32) -> Option<u32> {
        let owner = self.parent(body);
        (owner != ROOT
            && matches!(
                self.name(owner),
                "ClassDeclaration" | "EnumDeclaration" | "RecordDeclaration"
            ))
        .then_some(owner)
    }

    fn event_types(&self, method: u32, annotations: &[Vec<String>]) -> Vec<String> {
        if !annotations
            .iter()
            .any(|carried| carried.first().is_some_and(|name| name == lifecycle::EVENT_LISTENER))
        {
            return Vec::new();
        }
        let listed: Vec<String> = self
            .declared_annotations(method)
            .into_iter()
            .flat_map(|annotation| self.below(annotation).collect::<Vec<_>>())
            .filter(|node| self.name(*node) == "ClassLiteral")
            .filter_map(|literal| self.tree.nodes[literal as usize].children.first().copied())
            .filter_map(|kind| self.class_name(self.node_type(kind)))
            .collect();
        if !listed.is_empty() {
            return listed;
        }
        self.kids_named(method, "FormalParameters")
            .into_iter()
            .flat_map(|parameters| self.kids_named(parameters, "FormalParameter"))
            .filter_map(|parameter| self.class_name(self.node_type(parameter)))
            .collect()
    }

    fn own_unit(&self, id: u32, bound: &BTreeSet<(String, String)>) -> Unit {
        let is_static = self.flag_of(id, "Static");
        match self.name(id) {
            "ConstructorDeclaration" => Unit {
                moments: [Moment::Init, Moment::Construction].into(),
                per_instance: true,
                class_init: false,
            },
            "Initializer" | "FieldDeclaration" if is_static => Unit {
                moments: BTreeSet::new(),
                per_instance: false,
                class_init: true,
            },
            "Initializer" | "FieldDeclaration" => Unit {
                moments: [Moment::Init, Moment::Construction].into(),
                per_instance: true,
                class_init: false,
            },
            "MethodDeclaration" => {
                let body = self.parent(id);
                let Some(owner) = self.owner_of(body) else {
                    return Unit::default();
                };
                let annotations = self.annotations_on(id);
                let events = self.event_types(id, &annotations);
                let name = self.text_of(id, "Name").unwrap_or_default();
                let parameters = match self.tree.attribute(self.file, id, "Arity") {
                    Some(Value::Whole(arity)) => arity as usize,
                    _ => 0,
                };
                let declared = Declared {
                    name: &name,
                    parameters,
                    is_static,
                    annotations: &annotations,
                    events: &events,
                };
                let mut moments: BTreeSet<Moment> =
                    lifecycle::moments_of(&declared, &|kind| self.node_type_is(owner, kind, false))
                        .into_iter()
                        .collect();
                let class = self.chain(owner);
                if parameters == 0 && bound.contains(&(class.to_string(), name.to_string())) {
                    moments.extend([Moment::Init, Moment::PostConstruct]);
                }
                if self.binds(owner, &name, parameters, is_static) {
                    moments.insert(Moment::Init);
                }
                Unit {
                    moments,
                    per_instance: false,
                    class_init: false,
                }
            }
            _ => Unit::default(),
        }
    }

    /// A setter of a class the container binds from configuration (`@ConfigurationProperties`).
    fn binds(&self, owner: u32, name: &str, parameters: usize, is_static: bool) -> bool {
        !is_static
            && parameters == 1
            && name.len() > 3
            && name.starts_with("set")
            && self.annotations_on(owner).iter().any(|carried| {
                carried
                    .iter()
                    .any(|found| lifecycle::BOUND_PROPERTIES.contains(&found.as_str()))
            })
    }

    /// The unit a node runs in: its nearest method, constructor, initializer or field initializer, through every lambda
    /// that a call runs before it returns. `None` inside code that runs at some other time (a lambda kept or handed
    /// elsewhere, an anonymous class) or outside any unit.
    fn unit_of(&self, node: u32) -> Option<u32> {
        let mut at = node;
        loop {
            let up = self.parent(at);
            if up == ROOT {
                return None;
            }
            match self.name(up) {
                "MethodDeclaration" | "ConstructorDeclaration" | "Initializer" => return Some(up),
                "FieldDeclaration" => return (self.name(at) == "VariableDeclarator").then_some(up),
                "LambdaExpression" => {
                    let list = self.parent(up);
                    let call = if list == ROOT { ROOT } else { self.parent(list) };
                    let now = call != ROOT
                        && self.name(list) == "ArgumentList"
                        && self.name(call) == "MethodCall"
                        && self.text_of(call, "MethodName").is_some_and(|name| {
                            RUNS_NOW.contains(&&*name) || (RUNS_WITH_CHAIN.contains(&&*name) && self.pulled(call))
                        });
                    if !now {
                        return None;
                    }
                }
                "ClassBody" | "AnonymousClassDeclaration" | "EnumBody" | "RecordBody" => return None,
                _ => {}
            }
            at = up;
        }
    }

    /// Whether a call or method reference not placed on the object itself may still reach a method of the class whose
    /// body is given: its receiver's type is that class, or is unknown and the receiver is a name (a variable, field or
    /// type) rather than the result of another call.
    fn may_reach(&self, call: u32, body: u32) -> bool {
        let Some(receiver) = self.tree.nodes[call as usize].children.first().copied() else {
            return true;
        };
        if self.name(receiver) == "ArgumentList" || self.name(receiver) == "ThisExpression" {
            return true;
        }
        let owner = self.parent(body);
        let simple = if owner == ROOT {
            None
        } else {
            self.text_of(owner, "SimpleName")
        };
        match (self.class_name(self.node_type(receiver)), simple) {
            (Some(kind), Some(simple)) => kind.rsplit(['.', '$']).next() == Some(&*simple),
            _ => matches!(
                self.name(receiver),
                "VariableAccess" | "FieldAccess" | "AmbiguousName" | "TypeExpression"
            ),
        }
    }

    /// Whether a method reference is handed straight to a call that runs it before returning.
    fn handed_now(&self, reference: u32) -> bool {
        let list = self.parent(reference);
        let call = if list == ROOT { ROOT } else { self.parent(list) };
        call != ROOT
            && self.name(list) == "ArgumentList"
            && self.name(call) == "MethodCall"
            && self
                .text_of(call, "MethodName")
                .is_some_and(|name| RUNS_NOW.contains(&&*name))
    }

    /// Whether a stream step is the receiver, directly or through other steps, of a terminal call.
    fn pulled(&self, step: u32) -> bool {
        let mut at = step;
        loop {
            let up = self.parent(at);
            if up == ROOT || self.name(up) != "MethodCall" || self.tree.nodes[up as usize].children.first() != Some(&at)
            {
                return false;
            }
            match self.text_of(up, "MethodName") {
                Some(name) if TERMINALS.contains(&&*name) => return true,
                Some(name)
                    if RUNS_WITH_CHAIN.contains(&&*name)
                        || &*name == "distinct"
                        || &*name == "limit"
                        || &*name == "skip" =>
                {
                    at = up
                }
                _ => return false,
            }
        }
    }

    /// The name a call or method reference calls on the object itself (no receiver, or `this`), if it does.
    fn own_call(&self, node: u32) -> Option<Arc<str>> {
        let first = *self.tree.nodes[node as usize].children.first()?;
        let own = match self.name(node) {
            "MethodCall" => {
                self.name(first) == "ArgumentList"
                    || (self.name(first) == "ThisExpression" && self.tree.nodes[first as usize].children.is_empty())
            }
            "MethodReference" => {
                self.name(first) == "ThisExpression" && self.tree.nodes[first as usize].children.is_empty()
            }
            _ => false,
        };
        if own { self.text_of(node, "MethodName") } else { None }
    }

    fn build_context(&self) -> FileContext {
        let bound = self.init_methods();
        let mut units: HashMap<u32, Unit> = HashMap::new();
        let mut helpers: Vec<(u32, u32, Arc<str>)> = Vec::new();
        for (id, node) in self.tree.nodes.iter().enumerate() {
            let id = id as u32;
            if !matches!(
                node.name,
                "MethodDeclaration" | "ConstructorDeclaration" | "Initializer" | "FieldDeclaration"
            ) {
                continue;
            }
            let unit = self.own_unit(id, &bound);
            if node.name == "MethodDeclaration"
                && unit.moments.is_empty()
                && self.text_of(id, "Visibility").as_deref() == Some("private")
            {
                if let Some(name) = self.text_of(id, "Name") {
                    helpers.push((id, self.parent(id), name));
                }
            }
            units.insert(id, unit);
        }
        let calls: Vec<(u32, Arc<str>, bool)> = ["MethodCall", "MethodReference"]
            .iter()
            .flat_map(|kind| self.tree.named.get(kind).into_iter().flatten().copied())
            .filter_map(|call| {
                let name = self.text_of(call, "MethodName")?;
                let placed =
                    self.own_call(call).is_some() && (self.name(call) == "MethodCall" || self.handed_now(call));
                Some((call, name, placed))
            })
            .collect();
        for _ in 0..8 {
            let mut changed = false;
            for (helper, body, name) in &helpers {
                let callers: Vec<Option<Unit>> = calls
                    .iter()
                    .filter(|(call, called, placed)| {
                        let inside = *call > *body && *call <= self.tree.last[*body as usize];
                        called == name && if *placed { inside } else { self.may_reach(*call, *body) }
                    })
                    .map(|(call, _, placed)| {
                        let unit = if *placed { self.unit_of(*call) } else { None };
                        unit.filter(|unit| unit != helper)
                            .and_then(|unit| units.get(&unit).cloned())
                    })
                    .collect();
                let inherited = if callers.is_empty() || callers.iter().any(Option::is_none) {
                    Unit::default()
                } else {
                    let callers: Vec<Unit> = callers.into_iter().flatten().collect();
                    Unit {
                        moments: callers.iter().skip(1).fold(callers[0].moments.clone(), |all, unit| {
                            all.intersection(&unit.moments).copied().collect()
                        }),
                        per_instance: callers.iter().any(|unit| unit.per_instance),
                        class_init: callers.iter().all(|unit| unit.class_init),
                    }
                };
                if units.get(helper) != Some(&inherited) {
                    units.insert(*helper, inherited);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        FileContext { units }
    }

    fn context(&self) -> &FileContext {
        self.context.get_or_init(|| self.build_context())
    }

    fn unit_facts(&self, node: u32) -> Option<&Unit> {
        let unit = if matches!(
            self.name(node),
            "MethodDeclaration" | "ConstructorDeclaration" | "Initializer"
        ) {
            Some(node)
        } else {
            self.unit_of(node)
        };
        self.context().units.get(&unit?)
    }

    /// `nitpicker:runsAt(name, ...)`: the code at the node runs only at one of the named moments.
    pub fn runs_at(&self, node: u32, names: &[String]) -> bool {
        let wanted = wanted(names);
        self.unit_facts(node).is_some_and(|unit| {
            unit.moments.iter().any(|moment| wanted.contains(moment))
                || (wanted.contains(&Moment::Init) && unit.class_init)
        })
    }

    /// The field a node names: a field declaration, or a variable name in one.
    fn field_of(&self, node: u32) -> Option<(u32, Arc<str>)> {
        let declaration = match self.name(node) {
            "FieldDeclaration" => node,
            "VariableId" => {
                let declarator = self.parent(node);
                let declaration = if declarator == ROOT {
                    ROOT
                } else {
                    self.parent(declarator)
                };
                if declaration == ROOT || self.name(declaration) != "FieldDeclaration" {
                    return None;
                }
                declaration
            }
            _ => return None,
        };
        let declarators = self.kids_named(declaration, "VariableDeclarator");
        let [declarator] = declarators.as_slice() else {
            return None;
        };
        let name = self
            .kids_named(*declarator, "VariableId")
            .first()
            .and_then(|id| self.text_of(*id, "Name"))?;
        Some((declaration, name))
    }

    /// Whether a unit declares a local, parameter or lambda parameter of the field's name, which hides the field there.
    fn hides(&self, unit: u32, name: &str) -> bool {
        self.below(unit).any(|node| {
            self.name(node) == "VariableId" && self.text_of(node, "Name").as_deref() == Some(name) && {
                let declarator = self.parent(node);
                declarator == ROOT || self.name(self.parent(declarator)) != "FieldDeclaration"
            }
        })
    }

    /// What a use of the field does to it, from where it stands.
    fn use_of(&self, access: u32) -> Use {
        let up = self.parent(access);
        let first = |of: u32| self.tree.nodes[of as usize].children.first().copied();
        match self.name(up) {
            "AssignmentExpression" if first(up) == Some(access) => Use::Write,
            "UnaryExpression"
                if self
                    .text_of(up, "Operator")
                    .is_some_and(|operator| matches!(&*operator, "++" | "--")) =>
            {
                Use::Write
            }
            "MethodCall" if first(up) == Some(access) => match self.text_of(up, "MethodName") {
                Some(name) if MUTATORS.contains(&&*name) => Use::Change,
                Some(name) if READERS.contains(&&*name) => Use::Read,
                _ => Use::Escape,
            },
            "ForeachStatement" if self.tree.nodes[up as usize].children.get(1) == Some(&access) => Use::Read,
            _ => Use::Escape,
        }
    }

    /// `nitpicker:writtenOnlyAt` and `nitpicker:changedOnlyAt`: every write of a private field of the file (and, when
    /// `changes` is set, every call that changes the collection it holds) runs at one of the named moments, and the
    /// field is never handed out, viewed or read by another class. A write of the name through another receiver
    /// (`other.field = x`) or of a local that hides the field counts as a write at no known moment. Container injection and a static or instance
    /// initializer of the declaring class count as set-up.
    pub fn only_at(&self, node: u32, names: &[String], changes: bool) -> bool {
        let Some((declaration, name)) = self.field_of(node) else {
            return false;
        };
        if self.text_of(declaration, "Visibility").as_deref() != Some("private") {
            return false;
        }
        let wanted = wanted(names);
        let is_static = self.flag_of(declaration, "Static");
        let Some(body) = Some(self.parent(declaration)).filter(|body| *body != ROOT) else {
            return false;
        };
        let allowed = |unit: &Unit| {
            (is_static && unit.class_init)
                || (!(is_static && unit.per_instance) && unit.moments.iter().any(|moment| wanted.contains(moment)))
        };
        for access in self.below(body) {
            let kind = self.name(access);
            let named = matches!(kind, "VariableAccess" | "FieldAccess")
                && self.text_of(access, "Name").as_deref() == Some(&*name);
            if !named {
                continue;
            }
            let unit = self.unit_of(access);
            let on_this = kind == "VariableAccess"
                || self.tree.nodes[access as usize]
                    .children
                    .first()
                    .is_some_and(|first| self.name(*first) == "ThisExpression");
            let effect = self.use_of(access);
            let counted = match effect {
                Use::Write => true,
                Use::Change | Use::Escape => changes,
                Use::Read => false,
            };
            if !counted {
                continue;
            }
            let at_setup = unit
                .and_then(|unit| self.context().units.get(&unit))
                .is_some_and(allowed);
            if !at_setup || !on_this || effect == Use::Escape {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Use {
    Read,
    Write,
    Change,
    Escape,
}

fn wanted(names: &[String]) -> BTreeSet<Moment> {
    names
        .iter()
        .filter_map(|name| Moment::named(name))
        .flatten()
        .copied()
        .collect()
}

/// The `nitpicker:` functions, by name and argument count; `None` for a name that is not one of them.
pub fn call(machine: &Machine, name: &str, arguments: &[Seq], focus: &Focus) -> Option<Seq> {
    if !name.starts_with("nitpicker:") {
        return None;
    }
    if name == "nitpicker:callKind" && arguments.is_empty() {
        let kind = match focus.item {
            Some(Item::Node(node)) => machine.call_kind(*node),
            _ => "",
        };
        return Some(Seq::text(kind));
    }
    let Some(Item::Node(node)) = focus.item else {
        return Some(Seq::flag(false));
    };
    let names: Vec<String> = arguments.iter().map(|argument| machine.string(argument)).collect();
    Some(Seq::flag(match name {
        "nitpicker:runsAt" if !names.is_empty() => machine.runs_at(*node, &names),
        "nitpicker:writtenOnlyAt" if !names.is_empty() => machine.only_at(*node, &names, false),
        "nitpicker:changedOnlyAt" if !names.is_empty() => machine.only_at(*node, &names, true),
        "nitpicker:injected" if names.is_empty() => machine.injected(*node),
        "nitpicker:leavesLoops" if names.is_empty() => machine.leaves_loops(*node),
        "nitpicker:polling" if names.is_empty() => machine.polling(*node),
        "nitpicker:inMemoryLock" if names.is_empty() => machine.in_memory_lock(*node),
        "nitpicker:supportClass" if names.is_empty() => machine.support_class(*node),
        "nitpicker:comparesIdentity" if names.is_empty() => machine.compares_identity(*node),
        "nitpicker:declaresBean" if names.is_empty() => machine.declares_bean(*node),
        "nitpicker:runsAsync" if names.is_empty() => machine.runs_async(*node),
        "nitpicker:reflectedInTests" if names.is_empty() => machine.reflected_in_tests(*node),
        _ => return None,
    }))
}

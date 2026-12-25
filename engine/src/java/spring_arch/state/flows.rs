//! `state/flow/Flows.java`: reads the method bodies of the run's classes and analyses each method once, on demand, so
//! that a call can use what its callee returns. A callee that is being analysed further up (recursion), or one
//! more than 128 calls deep, counts as unknown for that caller.
use super::super::super::bytecode::analysis;
use super::super::super::bytecode::class::{ACC_ABSTRACT, ACC_NATIVE, ACC_STATIC, ClassFile, Method, Options};
use super::super::super::bytecode::descriptor;
use super::super::Classes;
use super::flow::MethodFlow;
use super::interpreter::FlowInterpreter;
use super::library::Library;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

const PASSES: usize = 4;
const DEPTH: usize = 128;
const CONTINUATION: &str = "kotlin.coroutines.jvm.internal.ContinuationImpl";
const ACC_ENUM: u16 = 0x4000;

/// A method of a class of the run: the class's internal name and the method as the class file has it.
pub struct Declared {
    pub owner: String,
    pub method: Rc<Method>,
}

pub struct Flows<'a> {
    pub classes: &'a Classes,
    pub library: Library<'a>,
    /// Every method of the run's classes by `owner.name desc`, in the order of `keys`.
    pub declared: HashMap<String, Declared>,
    pub keys: Vec<String>,
    stateful: &'a HashSet<String>,
    analyzed: HashMap<String, Option<Rc<MethodFlow>>>,
    running: HashSet<String>,
    resolved: HashMap<String, Vec<(String, String)>>,
    superclass: HashMap<String, String>,
    subclasses: HashMap<String, Vec<String>>,
}

/// The run's classes by internal name, the classes they extend or implement among them, and their method bodies.
fn read(
    classes: &Classes,
) -> (
    Vec<(String, ClassFile)>,
    HashMap<String, String>,
    HashMap<String, Vec<String>>,
) {
    let mut files = Vec::new();
    for directory in &classes.main_dirs {
        super::super::web::class_files(directory, &mut files);
    }
    let options = Options {
        skip_frames: true,
        ..Options::default()
    };
    let mut read = BTreeMap::new();
    for file in files {
        let Some(class) = std::fs::read(&file)
            .ok()
            .and_then(|bytes| ClassFile::read(&bytes, options).ok())
        else {
            continue;
        };
        if classes.main.contains_key(&class.name.replace('/', ".")) {
            read.entry(class.name.to_string()).or_insert(class);
        }
    }
    let mut superclass = HashMap::new();
    let mut children: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (name, class) in &classes.main {
        let internal = name.replace('.', "/");
        if let Some(parent) = class.superclass.as_ref().map(|parent| parent.replace('.', "/")) {
            if classes
                .main
                .contains_key(class.superclass.as_deref().unwrap_or_default())
            {
                superclass.insert(internal.clone(), parent.clone());
            }
            children.entry(parent).or_default().insert(internal.clone());
        }
        for parent in &class.interfaces {
            children
                .entry(parent.replace('.', "/"))
                .or_default()
                .insert(internal.clone());
        }
    }
    let mut subclasses = HashMap::new();
    for name in classes.main.keys() {
        let internal = name.replace('.', "/");
        let (mut found, mut pending) = (BTreeSet::new(), vec![internal.clone()]);
        while let Some(current) = pending.pop() {
            for child in children.get(&current).into_iter().flatten() {
                if found.insert(child.clone()) {
                    pending.push(child.clone());
                }
            }
        }
        subclasses.insert(internal, found.into_iter().collect());
    }
    (read.into_iter().collect(), superclass, subclasses)
}

impl<'a> Flows<'a> {
    pub fn new(classes: &'a Classes, stateful: &'a HashSet<String>) -> Flows<'a> {
        let (read, superclass, subclasses) = read(classes);
        let (mut declared, mut keys) = (HashMap::new(), Vec::new());
        for (owner, class) in read {
            for method in class.methods {
                let key = format!("{owner}.{}{}", method.name, method.desc);
                if !declared.contains_key(&key) {
                    keys.push(key.clone());
                }
                declared.insert(
                    key,
                    Declared {
                        owner: owner.clone(),
                        method: Rc::new(method),
                    },
                );
            }
        }
        Flows {
            classes,
            library: Library::new(classes),
            declared,
            keys,
            stateful,
            analyzed: HashMap::new(),
            running: HashSet::new(),
            resolved: HashMap::new(),
            superclass,
            subclasses,
        }
    }

    pub fn of(&mut self, key: &str) -> Option<Rc<MethodFlow>> {
        if let Some(done) = self.analyzed.get(key) {
            return done.clone();
        }
        let found = self.declared.get(key)?;
        let (owner, method) = (found.owner.clone(), found.method.clone());
        if self.running.len() >= DEPTH || !self.running.insert(key.to_string()) {
            return None;
        }
        let flow = self.analyze(&owner, &method).map(Rc::new);
        self.running.remove(key);
        self.analyzed.insert(key.to_string(), flow.clone());
        flow
    }

    /// `targets`: the analysed methods a call can run, with the class that declares each.
    pub fn targets(&mut self, owner: &str, name: &str, desc: &str, dispatch: bool) -> Vec<(String, Rc<MethodFlow>)> {
        let declarations = self.declarations(owner, name, desc, dispatch);
        declarations
            .into_iter()
            .filter_map(|(key, declaring)| self.of(&key).map(|flow| (declaring, flow)))
            .collect()
    }

    fn declarations(&mut self, owner: &str, name: &str, desc: &str, dispatch: bool) -> Vec<(String, String)> {
        let cache = format!("{owner}.{name}{desc}{dispatch}");
        if let Some(found) = self.resolved.get(&cache) {
            return found.clone();
        }
        let mut found: Vec<(String, String)> = Vec::new();
        let start = self.is_project_class(owner);
        let mut current = start.then(|| owner.to_string());
        while let Some(kind) = current {
            let key = format!("{kind}.{name}{desc}");
            if self.declared.contains_key(&key) {
                found.push((key, kind));
                break;
            }
            current = self.superclass.get(&kind).cloned();
        }
        if dispatch && start {
            for subclass in self.subclasses.get(owner).into_iter().flatten() {
                let key = format!("{subclass}.{name}{desc}");
                if self.declared.contains_key(&key) && !found.iter().any(|(seen, _)| *seen == key) {
                    found.push((key, subclass.clone()));
                }
            }
        }
        self.resolved.insert(cache, found.clone());
        found
    }

    pub fn superclass(&self, internal: &str) -> Option<&String> {
        self.superclass.get(internal)
    }

    pub fn subclasses(&self, internal: &str) -> &[String] {
        self.subclasses.get(internal).map_or(&[], Vec::as_slice)
    }

    pub fn is_stateful(&self, internal: &str) -> bool {
        self.stateful.contains(internal)
    }

    pub fn is_project_class(&self, internal: &str) -> bool {
        self.classes.main.contains_key(&internal.replace('/', "."))
    }

    pub fn is_enum(&self, internal: &str) -> bool {
        self.classes
            .main
            .get(&internal.replace('/', "."))
            .is_some_and(|class| class.access & ACC_ENUM != 0)
    }

    pub fn is_continuation(&self, internal: &str) -> bool {
        self.is_project_class(internal) && self.classes.assignable(&internal.replace('/', "."), CONTINUATION)
    }

    fn analyze(&mut self, owner: &str, method: &Method) -> Option<MethodFlow> {
        if method.access & (ACC_ABSTRACT | ACC_NATIVE) != 0 {
            return None;
        }
        let instance = method.access & ACC_STATIC == 0;
        let mut spilled = HashMap::new();
        for pass in 0..PASSES {
            let flow = MethodFlow::new(owner, &method.name, &method.desc, instance, names(method));
            let mut interpreter = FlowInterpreter::new(method, flow, self, &mut spilled);
            analysis::analyze(owner, method, &mut interpreter).ok()?;
            let (flow, grew) = interpreter.finish();
            if !grew || pass == PASSES - 1 {
                return Some(flow);
            }
        }
        None
    }
}

/// `names`: `this`, then each argument's name from the local variable table, else `argument <n>`.
fn names(method: &Method) -> Vec<String> {
    let mut names = Vec::new();
    let mut slot = 0;
    if method.access & ACC_STATIC == 0 {
        names.push("this".to_string());
        slot += 1;
    }
    let locals = method.code.as_ref().map_or(&[][..], |code| code.locals.as_slice());
    for argument in descriptor::arguments(&method.desc) {
        let named = locals
            .iter()
            .find(|variable| usize::from(variable.index) == slot)
            .map(|variable| variable.name.to_string());
        names.push(named.unwrap_or_else(|| format!("argument {}", names.len())));
        slot += usize::from(descriptor::size(argument));
    }
    names
}

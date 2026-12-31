//! `state/flow/Flows.java`: reads the method bodies of the run's classes and analyses each method once, on demand, so
//! that a call can use what its callee returns. A callee that is being analysed further up (recursion), or one
//! more than 128 calls deep, counts as unknown for that caller.
use super::super::super::bytecode::analysis;
use super::super::super::bytecode::class::{ACC_ABSTRACT, ACC_NATIVE, ACC_STATIC, ClassFile, Method, Options};
use super::super::super::bytecode::descriptor;
use super::super::{Classes, beans};
use super::dotted;
use super::flow::{MethodFlow, Target};
use super::interpreter::FlowInterpreter;
use super::library::Library;
use std::collections::{BTreeMap, HashMap, HashSet};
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
    resolved: HashMap<Target, Rc<Vec<(String, String)>>>,
    superclass: HashMap<String, String>,
    subclasses: HashMap<String, Vec<String>>,
}

/// The bodies of the run's classes by internal name.
fn read(classes: &Classes) -> BTreeMap<String, ClassFile> {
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
        let bytes = std::fs::read(&file).ok();
        let class = bytes.and_then(|bytes| ClassFile::read(&bytes, options).ok());
        if let Some(class) = class.filter(|class| classes.main.contains_key(&dotted(&class.name))) {
            read.entry(class.name.to_string()).or_insert(class);
        }
    }
    read
}

fn internal(name: &str) -> String {
    name.replace('.', "/")
}

/// The superclass of each class of the run that extends another one.
fn superclasses(classes: &Classes) -> HashMap<String, String> {
    classes
        .main
        .iter()
        .filter_map(|(name, class)| Some((name, class.superclass.as_ref()?)))
        .filter(|(_, parent)| classes.main.contains_key(*parent))
        .map(|(name, parent)| (internal(name), internal(parent)))
        .collect()
}

/// The classes of the run that extend or implement each one, directly or not.
fn all_subclasses(classes: &Classes) -> HashMap<String, Vec<String>> {
    let children = beans::children(classes);
    let below = |name: &str| beans::subclasses(&children, name).into_iter().map(internal).collect();
    classes.main.keys().map(|name| (internal(name), below(name))).collect()
}

impl<'a> Flows<'a> {
    pub fn new(classes: &'a Classes, stateful: &'a HashSet<String>) -> Flows<'a> {
        let (mut declared, mut keys) = (HashMap::new(), Vec::new());
        let bodies = read(classes)
            .into_iter()
            .flat_map(|(owner, class)| class.methods.into_iter().map(move |method| (owner.clone(), method)));
        for (owner, method) in bodies {
            let key = format!("{owner}.{}{}", method.name, method.desc);
            if !declared.contains_key(&key) {
                keys.push(key.clone());
            }
            let method = Rc::new(method);
            declared.insert(key, Declared { owner, method });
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
            superclass: superclasses(classes),
            subclasses: all_subclasses(classes),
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
    pub fn targets(&mut self, target: &Target) -> Vec<(String, Rc<MethodFlow>)> {
        self.declarations(target)
            .iter()
            .filter_map(|(key, declaring)| self.of(key).map(|flow| (declaring.clone(), flow)))
            .collect()
    }

    /// The methods a call can run, each by its key with the class that declares it. They are worked out once.
    fn declarations(&mut self, target: &Target) -> Rc<Vec<(String, String)>> {
        if let Some(found) = self.resolved.get(target) {
            return found.clone();
        }
        let found = Rc::new(self.resolve(target));
        self.resolved.insert(target.clone(), found.clone());
        found
    }

    fn resolve(&self, target: &Target) -> Vec<(String, String)> {
        self.versions(target, &|key, class| {
            self.declared
                .contains_key(key)
                .then(|| (key.to_string(), class.to_string()))
        })
    }

    /// The versions of a method a call can run, as `known` gives them for a key and a class: the one the class
    /// declares or inherits, then those of its subclasses when the call dispatches.
    pub fn versions<T: PartialEq>(&self, target: &Target, known: &dyn Fn(&str, &str) -> Option<T>) -> Vec<T> {
        if !self.is_project_class(&target.owner) {
            return Vec::new();
        }
        let version = |class: &str| known(&format!("{class}.{}{}", target.name, target.desc), class);
        let own = Some(&*target.owner);
        let above = std::iter::successors(own, |class| self.superclass.get(*class).map(String::as_str));
        let mut chain = above.take(self.superclass.len() + 1);
        let mut found: Vec<T> = chain.find_map(version).into_iter().collect();
        if target.dispatch {
            let below = self.subclasses.get(&*target.owner).into_iter().flatten();
            for overriding in below.filter_map(|class| version(class)) {
                if !found.contains(&overriding) {
                    found.push(overriding);
                }
            }
        }
        found
    }

    pub fn is_stateful(&self, internal: &str) -> bool {
        self.stateful.contains(internal)
    }

    pub fn is_project_class(&self, internal: &str) -> bool {
        self.classes.main.contains_key(&dotted(internal))
    }

    pub fn is_enum(&self, internal: &str) -> bool {
        self.classes
            .main
            .get(&dotted(internal))
            .is_some_and(|class| class.access & ACC_ENUM != 0)
    }

    pub fn is_continuation(&self, internal: &str) -> bool {
        self.is_project_class(internal) && self.classes.assignable(&dotted(internal), CONTINUATION)
    }

    fn analyze(&mut self, owner: &str, method: &Method) -> Option<MethodFlow> {
        if method.access & (ACC_ABSTRACT | ACC_NATIVE) != 0 {
            return None;
        }
        let mut spilled = HashMap::new();
        for pass in 0..PASSES {
            let flow = MethodFlow::new(owner, method, names(method));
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

//! Runs the code of a project over values, to see which rows reach an answer.
mod calls;
mod expressions;
mod statements;
mod values;

use super::answers::{Answering, Entry, Facts, Found};
use super::load::Project;
use super::models::Models;
use super::value::{Closure, Heap, Scope, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub use calls::root;
pub use values::copies::Exposed;

/// How deep calls are followed, and how much one entry may run.
const DEPTH: usize = 12;
const STEPS: usize = 40_000;

struct Names {
    values: HashMap<String, Value>,
    parent: Option<Scope>,
}

/// The function that is running.
pub struct Frame {
    pub module: usize,
    pub scope: Scope,
    pub this: Option<Value>,
    /// What this function returns goes to the client.
    pub answers: bool,
    pub returned: Vec<Value>,
    pub branches: usize,
    pub stopped: bool,
    /// The variable that the `if` without an `else` around this code tests for being there.
    pub tested: Option<String>,
}

pub struct Machine<'p> {
    pub project: &'p Project,
    pub heap: Heap,
    scopes: Vec<Names>,
    modules: Vec<Option<Scope>>,
    pub models: Models,
    /// The models of Mongoose schemas that `model()` has named.
    pub named: HashMap<String, String>,
    pub facts: Facts,
    pub queue: Vec<Entry>,
    pub queued: HashSet<usize>,
    pub found: Found,
    pub answering: Answering,
    pub depth: usize,
    pub steps: usize,
    running: Vec<usize>,
    /// The exports being looked up, which a cycle of imports would ask for again.
    resolving: Vec<(usize, String)>,
    lookups: usize,
}

impl<'p> Machine<'p> {
    pub fn new(project: &'p Project) -> Machine<'p> {
        Machine {
            project,
            heap: Heap::default(),
            scopes: Vec::new(),
            modules: vec![None; project.modules.len()],
            models: Models::default(),
            named: HashMap::new(),
            facts: Facts::default(),
            queue: Vec::new(),
            queued: HashSet::new(),
            found: Found::default(),
            answering: Answering::default(),
            depth: 0,
            steps: 0,
            running: Vec::new(),
            resolving: Vec::new(),
            lookups: 0,
        }
    }

    pub fn scope(&mut self, parent: Option<Scope>) -> Scope {
        self.scopes.push(Names {
            values: HashMap::new(),
            parent,
        });
        self.scopes.len() - 1
    }

    pub fn declare(&mut self, scope: Scope, name: &str, value: Value) {
        self.scopes[scope].values.insert(name.to_string(), value);
    }

    fn holding(&self, mut scope: Scope, name: &str) -> Option<Scope> {
        loop {
            if self.scopes[scope].values.contains_key(name) {
                return Some(scope);
            }
            scope = self.scopes[scope].parent?;
        }
    }

    pub fn assign(&mut self, frame: &Frame, name: &str, value: Value) {
        let Some(scope) = self.holding(frame.scope, name) else {
            return self.declare(frame.scope, name, value);
        };
        let old = self.scopes[scope].values[name].clone();
        let skipped = frame.tested.as_deref() != Some(name);
        let keeps = (frame.branches > 0 && skipped) || matches!(value, Value::Unknown | Value::Empty);
        let value = if keeps { Value::union(old, value) } else { value };
        self.declare(scope, name, value);
    }

    /// The names of a module, after its statements have run.
    pub fn module(&mut self, module: usize) -> Scope {
        if let Some(scope) = self.modules[module] {
            return scope;
        }
        let scope = self.scope(None);
        self.modules[module] = Some(scope);
        self.initialise(module, scope);
        scope
    }

    pub fn lookup(&mut self, frame: &Frame, name: &str) -> Value {
        if let Some(scope) = self.holding(frame.scope, name) {
            return self.scopes[scope].values[name].clone();
        }
        self.imported(frame.module, name)
            .unwrap_or_else(|| Value::Package("".into(), name.to_string()))
    }

    fn imported(&mut self, module: usize, local: &str) -> Option<Value> {
        let project = self.project;
        let import = project.modules[module]
            .imports
            .iter()
            .find(|import| import.local == local)?;
        let found = project.imported(module, &import.source);
        Some(match (found, &import.name) {
            (Some(target), Some(name)) => self
                .exported(target, name, 0)
                .unwrap_or_else(|| Value::Package(import.source.as_str().into(), name.clone())),
            (Some(target), None) => Value::Namespace(target),
            (None, name) => {
                let name = name.clone().unwrap_or_default();
                Value::Package(import.source.as_str().into(), name)
            }
        })
    }

    pub fn exported(&mut self, module: usize, name: &str, depth: usize) -> Option<Value> {
        let asked = (module, name.to_string());
        if self.resolving.is_empty() {
            self.lookups = 0;
        }
        self.lookups += 1;
        if self.lookups > 500 || self.resolving.contains(&asked) {
            return None;
        }
        self.resolving.push(asked);
        let found = self.resolved_export(module, name, depth);
        self.resolving.pop();
        found
    }

    fn resolved_export(&mut self, module: usize, name: &str, depth: usize) -> Option<Value> {
        let project = self.project;
        let source = &project.modules[module];
        if let Some((_, local)) = source.exports.iter().find(|(exported, _)| exported == name) {
            let scope = self.module(module);
            if let Some(holder) = self.holding(scope, local) {
                return Some(self.scopes[holder].values[local].clone());
            }
            return self.imported(module, local);
        }
        for (exported, imported, from) in &source.re_exports {
            if depth > 6 || exported.as_deref().is_some_and(|exported| exported != name) {
                continue;
            }
            let Some(target) = project.imported(module, from) else {
                continue;
            };
            let wanted = imported.as_deref().unwrap_or(name);
            if let Some(found) = self.exported(target, wanted, depth + 1) {
                return Some(found);
            }
        }
        None
    }

    pub fn closure(&mut self, function: Arc<crate::typescript::syntax::Function>, frame: &Frame) -> Value {
        let this = frame.this.clone().map(Box::new);
        Value::Function(Arc::new(Closure {
            function,
            module: frame.module,
            scope: frame.scope,
            this,
        }))
    }

    /// Runs a function and gives what it returns.
    pub fn invoke(&mut self, closure: &Closure, arguments: &[Value], answers: bool) -> Value {
        let key = Arc::as_ptr(&closure.function) as usize;
        self.steps += 1;
        if self.depth >= DEPTH || self.steps > STEPS || self.running.contains(&key) {
            return Value::Unknown;
        }
        self.running.push(key);
        self.depth += 1;
        let scope = self.scope(Some(closure.scope));
        let mut frame = Frame {
            module: closure.module,
            scope,
            this: closure.this.as_deref().cloned(),
            answers,
            returned: Vec::new(),
            branches: 0,
            stopped: false,
            tested: None,
        };
        let function = closure.function.clone();
        for (at, parameter) in function.params.iter().enumerate() {
            let value = arguments.get(at).cloned().unwrap_or(Value::Unknown);
            self.bind(&mut frame, &parameter.pattern, value);
        }
        self.run(&mut frame, &function.body);
        self.depth -= 1;
        self.running.pop();
        frame.returned.into_iter().fold(Value::Unknown, Value::union)
    }
}

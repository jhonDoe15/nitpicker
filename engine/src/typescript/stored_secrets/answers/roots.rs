//! Which functions of a project are run, and which of them return their answer.
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::load::{Source, considered};
use crate::typescript::stored_secrets::models::classes::decorator;
use crate::typescript::stored_secrets::state::answering::Answering;
use crate::typescript::stored_secrets::value::{Responder, Scope, Value};
use crate::typescript::syntax::{Class, Function, Kind, Node, Param, Pattern, Stmt};
use std::sync::Arc;

/// Whether what an exported function of this file returns goes to the client.
fn returns_answer(source: &Source, name: &str) -> bool {
    let relative = &source.relative;
    let file = relative.rsplit('/').next().unwrap_or(relative);
    let stem = file.split('.').next().unwrap_or_default();
    let in_folder = |folder: &str| relative.split('/').any(|part| part == folder);
    source.directives.iter().any(|one| one == "use server")
        || (in_folder("pages") && matches!(name, "getServerSideProps" | "getStaticProps" | "getInitialProps"))
        || (in_folder("routes") && matches!(name, "loader" | "action"))
        || (matches!(stem, "+page" | "+layout") && file.contains(".server.") && name == "load")
}

fn internal(relative: &str) -> bool {
    relative.split('/').any(|part| part == "internal")
}

struct Root {
    module: usize,
    function: Arc<Function>,
    this: Option<Value>,
    name: String,
}

fn is_controller(class: &Class) -> bool {
    class.decorators.iter().any(|one| decorator(one).0 == "Controller")
}

/// The arrow functions that a class keeps in its properties.
fn arrows(class: &Class) -> impl Iterator<Item = (&String, &Arc<Function>)> {
    class.properties.iter().filter_map(|property| match &property.value {
        Some(Node {
            kind: Kind::Function(function),
            ..
        }) => Some((&property.name, function)),
        _ => None,
    })
}

impl Machine<'_> {
    pub(super) fn default_answering(&self) -> Answering {
        Answering {
            excluding: self.facts.excluding_all,
            ..Answering::default()
        }
    }

    pub fn arguments_for(&mut self, function: &Function) -> Vec<Value> {
        function.params.iter().map(|param| self.argument_for(param)).collect()
    }

    /// What a framework gives a parameter, known by its decorator or its name.
    fn argument_for(&mut self, param: &Param) -> Value {
        let decorated: Vec<&str> = param.decorators.iter().map(|one| decorator(one).0).collect();
        let name = match &param.pattern {
            Pattern::Name(name) => name.as_str(),
            _ => "",
        };
        let request = decorated.iter().any(|one| matches!(*one, "Req" | "Request"))
            || (decorated.is_empty() && matches!(name, "req" | "request"));
        let response = decorated.iter().any(|one| matches!(*one, "Res" | "Response"))
            || matches!(name, "res" | "response" | "reply");
        match (request, response) {
            (true, _) => match self.heap.record(Vec::new()) {
                Value::Ref(id) => Value::Request(id),
                other => other,
            },
            (false, true) => Value::Responder(Responder::Express),
            (false, false) => Value::Unknown,
        }
    }

    /// The functions, methods and arrow properties of a module.
    fn functions(&mut self, module: usize) -> Vec<Root> {
        let project = self.project;
        let scope = self.module(module);
        let mut found = Vec::new();
        let mut names = Vec::new();
        for statement in &project.modules[module].body {
            match statement {
                Stmt::Function(name, function) => found.push(Root {
                    module,
                    function: function.clone(),
                    this: None,
                    name: name.clone(),
                }),
                Stmt::Let(Pattern::Name(name), _) => names.push(name.clone()),
                Stmt::Class(class) => self.members(module, class, &mut found),
                _ => {}
            }
        }
        self.held_functions((module, scope), names, &mut found);
        found
    }

    /// The methods of a class. Those of a controller are queued as its routes.
    fn members(&mut self, module: usize, class: &Arc<Class>, found: &mut Vec<Root>) {
        if is_controller(class) {
            self.controller(module, class);
            return;
        }
        let instance = self.instance(class, module, &[]);
        let methods = class.methods.iter().filter(|method| method.name != "constructor");
        let methods = methods.map(|method| (&method.name, method));
        found.extend(methods.chain(arrows(class)).map(|(name, function)| Root {
            module,
            function: function.clone(),
            this: Some(instance.clone()),
            name: name.clone(),
        }));
    }

    /// The variables of a module that hold a function.
    fn held_functions(&mut self, (module, scope): (usize, Scope), names: Vec<String>, found: &mut Vec<Root>) {
        let frame = self.frame_of(module);
        for name in names {
            let mut probe = self.inner(&frame);
            probe.scope = scope;
            if let Value::Function(closure) = self.lookup(&probe, &name) {
                found.push(Root {
                    module: closure.module,
                    function: closure.function.clone(),
                    this: None,
                    name,
                });
            }
        }
    }

    fn drain(&mut self) {
        while let Some(entry) = self.queue.pop() {
            if internal(&self.project.sources[entry.closure.module].relative) {
                continue;
            }
            self.answering = entry.answering;
            self.answering.excluding |= self.facts.excluding_all;
            self.steps = 0;
            self.invoke(&entry.closure, &entry.arguments, entry.answers);
        }
        self.answering = self.default_answering();
    }

    fn considered_modules(&self) -> Vec<usize> {
        let considered = |module: &usize| {
            let relative = &self.project.sources[*module].relative;
            considered(relative) && !internal(relative)
        };
        (0..self.project.modules.len()).filter(considered).collect()
    }

    pub fn run_project(&mut self) {
        self.read_globals();
        self.classes();
        let modules = self.considered_modules();
        self.load(&modules);
        self.strategies();
        if self.facts.assigns_user && self.facts.deserialized {
            self.facts.user = None;
        }
        let roots = self.roots(&modules);
        self.sessions();
        self.drain();
        for root in roots {
            self.run_root(&root);
        }
    }

    /// Runs the statements of every module.
    fn load(&mut self, modules: &[usize]) {
        for &module in modules {
            self.steps = 0;
            self.module(module);
        }
    }

    fn roots(&mut self, modules: &[usize]) -> Vec<Root> {
        let mut roots = Vec::new();
        for &module in modules {
            self.steps = 0;
            roots.extend(self.functions(module));
        }
        roots
    }

    /// Runs a function that no route has queued.
    fn run_root(&mut self, root: &Root) {
        if self.queued.contains(&(Arc::as_ptr(&root.function) as usize)) {
            return;
        }
        let project = self.project;
        let exports = &project.modules[root.module].exports;
        let exported = exports.iter().any(|(_, local)| *local == root.name);
        let answers =
            root.function.is_action || (exported && returns_answer(&project.sources[root.module], &root.name));
        let mut frame = self.frame_of(root.module);
        frame.this.clone_from(&root.this);
        let Value::Function(closure) = frame.closure(root.function.clone()) else {
            return;
        };
        let arguments = self.arguments_for(&root.function);
        self.answering = self.default_answering();
        self.steps = 0;
        self.invoke(&closure, &arguments, answers);
        self.drain();
    }
}

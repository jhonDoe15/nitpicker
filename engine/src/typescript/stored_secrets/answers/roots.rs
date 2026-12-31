//! Which functions of a project are run, and which of them return their answer.
use super::Answering;
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::value::{Responder, Value};
use crate::typescript::syntax::{Function, Pattern, Stmt};
use std::sync::Arc;

/// Whether what an exported function of this file returns goes to the client.
fn returns_answer(relative: &str, directives: &[String], name: &str, exported: bool) -> bool {
    let file = relative.rsplit('/').next().unwrap_or(relative);
    let stem = file.split('.').next().unwrap_or_default();
    let in_folder = |folder: &str| relative.split('/').any(|part| part == folder);
    exported
        && (directives.iter().any(|one| one == "use server")
            || (in_folder("pages") && matches!(name, "getServerSideProps" | "getStaticProps" | "getInitialProps"))
            || (in_folder("routes") && matches!(name, "loader" | "action"))
            || (matches!(stem, "+page" | "+layout") && file.contains(".server.") && name == "load"))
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

impl Machine<'_> {
    pub(super) fn default_answering(&self) -> Answering {
        Answering {
            excluding: self.facts.excluding_all,
            ..Answering::default()
        }
    }

    pub fn arguments_for(&mut self, function: &Function) -> Vec<Value> {
        let given = function.params.iter().map(|param| {
            let decorated = param
                .decorators
                .iter()
                .map(|one| crate::typescript::stored_secrets::models::classes::decorator(one).0);
            let decorated: Vec<&str> = decorated.collect();
            let name = match &param.pattern {
                Pattern::Name(name) => name.as_str(),
                _ => "",
            };
            let request = decorated.iter().any(|one| matches!(*one, "Req" | "Request"))
                || (decorated.is_empty() && matches!(name, "req" | "request"));
            if request {
                let record = self.heap.record(Vec::new());
                match record {
                    Value::Ref(id) => Value::Request(id),
                    other => other,
                }
            } else if decorated.iter().any(|one| matches!(*one, "Res" | "Response"))
                || matches!(name, "res" | "response" | "reply")
            {
                Value::Responder(Responder::Express)
            } else {
                Value::Unknown
            }
        });
        given.collect()
    }

    /// The functions, methods and arrow properties of a module.
    fn functions(&mut self, module: usize) -> Vec<Root> {
        let scope = self.module(module);
        let source = &self.project.modules[module];
        let mut found = Vec::new();
        let mut names: Vec<(String, Value)> = Vec::new();
        for statement in &source.body {
            match statement {
                Stmt::Function(name, function) => {
                    found.push(Root {
                        module,
                        function: function.clone(),
                        this: None,
                        name: name.clone(),
                    });
                }
                Stmt::Let(Pattern::Name(name), _) => {
                    names.push((name.clone(), Value::Unknown));
                }
                Stmt::Class(class) => {
                    let controller = class.decorators.iter().any(|one| {
                        crate::typescript::stored_secrets::models::classes::decorator(one).0 == "Controller"
                    });
                    if controller {
                        self.controller(module, class);
                        continue;
                    }
                    let instance = self.instance(class.clone(), module, &[]);
                    for method in class.methods.iter().filter(|method| method.name != "constructor") {
                        let this = Some(instance.clone());
                        found.push(Root {
                            module,
                            function: method.clone(),
                            this,
                            name: method.name.clone(),
                        });
                    }
                    for property in &class.properties {
                        if let Some(crate::typescript::syntax::Node {
                            kind: crate::typescript::syntax::Kind::Function(function),
                            ..
                        }) = &property.value
                        {
                            let this = Some(instance.clone());
                            found.push(Root {
                                module,
                                function: function.clone(),
                                this,
                                name: property.name.clone(),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        let frame = self.frame_of(module);
        for (name, _) in names {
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
        found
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

    fn considered(&self, module: usize) -> bool {
        let relative = &self.project.sources[module].relative;
        crate::typescript::stored_secrets::load::considered(relative) && !internal(relative)
    }

    pub fn run_project(&mut self) {
        self.read_globals();
        self.classes();
        for module in 0..self.project.modules.len() {
            if self.considered(module) {
                self.steps = 0;
                self.module(module);
            }
        }
        self.strategies();
        if self.facts.assigns_user && self.facts.deserialized {
            self.facts.user = None;
        }
        let mut roots = Vec::new();
        for module in 0..self.project.modules.len() {
            if self.considered(module) {
                self.steps = 0;
                roots.extend(self.functions(module));
            }
        }
        self.sessions();
        self.drain();
        for root in roots {
            if self.queued.contains(&(Arc::as_ptr(&root.function) as usize)) {
                continue;
            }
            let source = &self.project.sources[root.module];
            let exported = self.project.modules[root.module]
                .exports
                .iter()
                .any(|(_, local)| *local == root.name);
            let answers =
                root.function.is_action || returns_answer(&source.relative, &source.directives, &root.name, exported);
            let mut frame = self.frame_of(root.module);
            frame.this.clone_from(&root.this);
            let Value::Function(closure) = self.closure(root.function.clone(), &frame) else {
                continue;
            };
            let arguments = self.arguments_for(&root.function);
            self.answering = self.default_answering();
            self.steps = 0;
            self.invoke(&closure, &arguments, answers);
            self.drain();
        }
    }
}

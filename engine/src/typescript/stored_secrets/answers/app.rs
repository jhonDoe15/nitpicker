//! What an app sets up once for its routes: interceptors, entity classes, sign-in and controllers.
use super::{Answering, Entry};
use crate::typescript::stored_secrets::eval::Machine;
use crate::typescript::stored_secrets::models::classes;
use crate::typescript::stored_secrets::value::{Library, Object, Value};
use crate::typescript::syntax::{Class, Kind, Node, Stmt};
use regex::Regex;
use std::sync::{Arc, LazyLock};

const HANDLERS: &[&str] = &["Get", "Post", "Put", "Patch", "Delete", "All", "Options", "Head"];

static INTERCEPTOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"useGlobalInterceptors\(([^;]*)\)|APP_INTERCEPTOR\s*,\s*useClass\s*:\s*(\w+)").expect("valid")
});
static CREATED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"new\s+(\w+)").expect("valid"));
/// A sign-in that the app replaces on the request.
static SIGNED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\breq(uest)?\.user\s*=[^=]").expect("valid"));
/// What may strip the rows of a library where the rule cannot follow it.
static STRIPPING: LazyLock<[(Regex, Library); 4]> = LazyLock::new(|| {
    let found = |pattern: &str| Regex::new(pattern).expect("valid");
    [
        (
            found(
                r#"mongoose\.set\(\s*['"]toJSON|mongoose\.plugin\(|\.pre\(\s*(/\^find|['"]find\w*['"])[\s\S]{0,200}?select\("#,
            ),
            Library::Mongoose,
        ),
        (found(r"\.\$use\(|\$extends\(\s*\{\s*query\b"), Library::Prisma),
        (found(r"@AfterLoad\(\)[\s\S]{0,200}?delete\s+this\."), Library::TypeOrm),
        (
            found(r"extends\s+Model\b[\s\S]{0,2000}?\btoJSON\s*\("),
            Library::Sequelize,
        ),
    ]
});
static REPLACED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"['"]json replacer['"]|\bres\.(json|send)\s*="#).expect("valid"));

impl Machine<'_> {
    /// Whether an interceptor of the project can change what an answer holds.
    pub fn is_transparent(&self, name: &str) -> bool {
        let declared = format!("class {name} ");
        let found = self
            .project
            .sources
            .iter()
            .find(|source| source.text.contains(&declared));
        found.is_some_and(|source| {
            !["map(", "plainToInstance", "instanceToPlain"]
                .iter()
                .any(|sign| source.text.contains(sign))
        })
    }

    pub fn read_globals(&mut self) {
        let project = self.project;
        for source in &project.sources {
            if !crate::typescript::stored_secrets::load::considered(&source.relative) {
                continue;
            }
            self.facts.replaced_json |= REPLACED.is_match(&source.text);
            self.facts.assigns_user |= SIGNED.is_match(&source.text);
            for (pattern, library) in STRIPPING.iter() {
                if pattern.is_match(&source.text) && !self.models.unreadable.contains(library) {
                    self.models.unreadable.push(*library);
                }
            }
            for found in INTERCEPTOR.captures_iter(&source.text) {
                let given = found.get(1).map_or("", |given| given.as_str());
                let created = CREATED.captures_iter(given).filter_map(|one| one.get(1));
                for name in created.chain(found.get(2)) {
                    if name.as_str() == "ClassSerializerInterceptor" {
                        self.facts.excluding_all = true;
                    } else if !self.is_transparent(name.as_str()) {
                        self.facts.unreadable_interceptor = true;
                    }
                }
            }
        }
    }

    /// What `@UseInterceptors` and the decorators of the project do to the answers of a controller.
    fn intercepted(&mut self, module: usize, decorators: &[Node], answering: &mut Answering) {
        for one in decorators {
            let (name, arguments) = classes::decorator(one);
            if name == "UseInterceptors" {
                for argument in arguments {
                    let used = match &argument.kind {
                        Kind::Name(used) => used.as_str(),
                        Kind::New(callee, _) => match &callee.kind {
                            Kind::Name(used) => used.as_str(),
                            _ => "",
                        },
                        _ => "",
                    };
                    if used == "ClassSerializerInterceptor" {
                        answering.excluding = true;
                    } else if !self.is_transparent(used) {
                        answering.silent = true;
                    }
                }
                continue;
            }
            let project = self.project;
            let import = project.modules[module]
                .imports
                .iter()
                .find(|import| import.local == name);
            let target = import.and_then(|import| project.imported(module, &import.source));
            let declared = [format!("function {name}("), format!("const {name} =")];
            let sources = project.sources.iter().enumerate();
            answering.silent |= sources
                .filter(|(at, source)| Some(*at) == target || declared.iter().any(|one| source.text.contains(one)))
                .any(|(_, source)| source.text.contains("UseInterceptors"));
        }
    }

    pub(super) fn controller(&mut self, module: usize, class: &Arc<Class>) {
        let instance = self.instance(class.clone(), module, &[]);
        for method in &class.methods {
            let handles = method
                .decorators
                .iter()
                .any(|one| HANDLERS.contains(&classes::decorator(one).0));
            if !handles {
                continue;
            }
            let mut answering = self.default_answering();
            answering.silent = self.facts.unreadable_interceptor;
            self.intercepted(module, &class.decorators, &mut answering);
            self.intercepted(module, &method.decorators, &mut answering);
            let mut frame = self.frame_of(module);
            frame.this = Some(instance.clone());
            let Value::Function(closure) = self.closure(method.clone(), &frame) else {
                continue;
            };
            let arguments = self.arguments_for(method);
            self.enqueue(Entry {
                closure,
                arguments,
                answers: true,
                answering,
            });
        }
    }

    /// The sign-in strategy of NestJS and Passport: what `validate` returns is `req.user`.
    pub(super) fn strategies(&mut self) {
        for module in 0..self.project.modules.len() {
            let body = &self.project.modules[module].body;
            let classes: Vec<Arc<Class>> = body
                .iter()
                .filter_map(|statement| match statement {
                    Stmt::Class(class) if class.parent.as_deref() == Some("PassportStrategy") => Some(class.clone()),
                    _ => None,
                })
                .collect();
            for class in classes {
                let Some(validate) = class.methods.iter().find(|method| method.name == "validate").cloned() else {
                    continue;
                };
                let instance = self.instance(class.clone(), module, &[]);
                let mut frame = self.frame_of(module);
                frame.this = Some(instance);
                if let Value::Function(closure) = self.closure(validate, &frame) {
                    self.steps = 0;
                    let user = self.invoke(&closure, &[], false);
                    let known = self.facts.user.take().unwrap_or(Value::Unknown);
                    self.facts.user = Some(Value::union(known, user));
                }
            }
        }
    }

    pub(super) fn classes(&mut self) {
        for module in 0..self.project.modules.len() {
            let body = &self.project.modules[module].body;
            let found: Vec<_> = body
                .iter()
                .filter_map(|statement| match statement {
                    Stmt::Class(class) => Some(class.clone()),
                    _ => None,
                })
                .collect();
            for class in found {
                let decorators = class.decorators.clone();
                if let Some(model) = classes::entity(&class, &decorators) {
                    let name = model.name.clone();
                    self.models.add(model);
                    if let Some(method) = class.methods.iter().find(|method| method.name == "toJSON").cloned() {
                        let frame = self.frame_of(module);
                        let written = self.closure(method, &frame);
                        self.written_by(&name, &written, false);
                    }
                }
            }
        }
    }

    /// The `callbacks` of NextAuth: what reaches `session.user` is sent to the browser.
    pub(super) fn sessions(&mut self) {
        let configs = std::mem::take(&mut self.facts.sessions);
        for config in configs {
            self.answering = self.default_answering();
            self.steps = 0;
            let Some(callbacks) = self.entry(&config, "callbacks") else {
                continue;
            };
            let user = self.authorized(&config);
            let token = self.heap.record(Vec::new());
            if let Some(Value::Function(jwt)) = self.entry(&callbacks, "jwt") {
                let given = self
                    .heap
                    .record(vec![("token".to_string(), token.clone()), ("user".to_string(), user)]);
                self.invoke(&jwt, &[given], false);
            }
            if let Some(Value::Function(session)) = self.entry(&callbacks, "session") {
                let given = vec![("session".to_string(), Value::Session), ("token".to_string(), token)];
                let given = self.heap.record(given);
                self.invoke(&session, &[given], true);
            }
        }
    }

    /// What `authorize` of a credentials provider returns.
    fn authorized(&mut self, config: &Value) -> Value {
        let Some(Value::Ref(providers)) = self.entry(config, "providers") else {
            return Value::Unknown;
        };
        let Object::Tuple(providers) = self.heap.get(providers).clone() else {
            return Value::Unknown;
        };
        let mut user = Value::Unknown;
        for provider in providers {
            if let Some(Value::Function(authorize)) = self.entry(&provider, "authorize") {
                let found = self.invoke(&authorize, &[Value::Unknown], false);
                user = Value::union(user, found);
            }
        }
        user
    }
}

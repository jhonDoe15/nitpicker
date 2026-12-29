mod axios;
mod clients;
mod helpers;
mod method;
mod text;

pub use text::agree;

pub use clients::{Client, changes_axios, client_of, replaces_fetch};
pub use helpers::{Helpers, uses};
pub use method::Method;
pub use text::{Alt, Part, Texts};

use crate::typescript::missing_routes::code::{At, Call, Env, Expr, Module, Modules};
use std::rc::Rc;

pub type Conditions = Vec<(String, bool)>;

pub struct Request {
    pub addresses: Vec<Alt>,
    pub methods: Vec<(Method, Conditions)>,
    pub is_fetch: bool,
}

pub struct Reader<'m> {
    pub modules: &'m Modules,
    pub changed: axios::Changed,
}

impl<'m> Reader<'m> {
    pub fn new(modules: &'m Modules, files: &[Rc<Module>]) -> Reader<'m> {
        Reader {
            modules,
            changed: changes_axios(modules, files),
        }
    }

    fn texts(&self) -> Texts<'m> {
        Texts { modules: self.modules }
    }

    pub fn request(&self, module: &Rc<Module>, call: &Call, env: Option<&Env>) -> Option<Request> {
        let client = client_of(self.modules, module, call, env);
        let args = self.arguments(module, call, env)?;
        let first = args.first()?;
        match client {
            Client::Fetch => {
                if matches!(self.modules.resolve(first, env).value, Expr::New(..)) && self.is_request(first, env) {
                    return None;
                }
                let methods = match args.get(1) {
                    Some(init) => self.texts().methods(init, env),
                    None => vec![(Method::Named("GET".into()), Vec::new())],
                };
                let addresses = self.texts().eval(first, env);
                Some(Request {
                    addresses,
                    methods: methods.into_iter().map(normalized).collect(),
                    is_fetch: true,
                })
            }
            Client::Swr => {
                let fetcher = self.modules.resolve(args.get(1)?, env);
                let is_fetch = matches!(&fetcher.value, Expr::Global(name) if name == "fetch");
                is_fetch.then(|| self.fixed(first, env, "GET"))
            }
            Client::Beacon => Some(self.fixed(first, env, "POST")),
            Client::Events => Some(self.fixed(first, env, "GET")),
            Client::Axios { verb, instance } => self.axios(&args, env, verb.as_deref(), instance),
            _ => None,
        }
    }

    fn is_request(&self, at: &At, env: Option<&Env>) -> bool {
        let found = self.modules.resolve(at, env);
        matches!(&found.value, Expr::New(callee, _) if matches!(&**callee, Expr::Global(name) if name == "Request"))
    }

    fn fixed(&self, address: &At, env: Option<&Env>, method: &str) -> Request {
        let methods = vec![(Method::Named(method.to_string()), Vec::new())];
        Request {
            addresses: self.texts().eval(address, env),
            methods,
            is_fetch: false,
        }
    }

    pub fn arguments(&self, module: &Rc<Module>, call: &Call, env: Option<&Env>) -> Option<Vec<At>> {
        let mut found = Vec::new();
        for argument in &call.args {
            match argument {
                Expr::Spread(spread) => {
                    let Expr::Rest(function, from) = &**spread else {
                        return None;
                    };
                    let env = env.filter(|env| env.function == *function && env.path == module.path)?;
                    found.extend(env.args.iter().skip(*from).map(|value| At::new(&env.caller, value)));
                }
                value => found.push(At::new(module, value)),
            }
        }
        Some(found)
    }
}

const CORRECTED: [&str; 6] = ["DELETE", "GET", "HEAD", "OPTIONS", "POST", "PUT"];

fn normalized((method, conditions): (Method, Conditions)) -> (Method, Conditions) {
    let method = match method {
        Method::Named(name) => {
            let upper = name.to_ascii_uppercase();
            Method::Named(if CORRECTED.contains(&upper.as_str()) {
                upper
            } else {
                name
            })
        }
        Method::Unknown => Method::Unknown,
    };
    (method, conditions)
}

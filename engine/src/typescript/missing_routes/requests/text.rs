use super::{Conditions, uses};
use crate::typescript::missing_routes::code::{At, Choice, Env, Expr, Modules};

const MAX_ALTERNATIVES: usize = 16;
const MAX_DEPTH: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Value { name: String, is_single: bool },
    Origin,
}

#[derive(Clone, Debug, Default)]
pub struct Alt {
    pub parts: Vec<Part>,
    pub conditions: Conditions,
}

pub struct Texts<'m> {
    pub modules: &'m Modules,
}

fn one(part: Part) -> Vec<Alt> {
    vec![Alt {
        parts: vec![part],
        conditions: Vec::new(),
    }]
}

fn value(name: &str) -> Vec<Alt> {
    one(Part::Value {
        name: name.to_string(),
        is_single: false,
    })
}

pub fn agree(left: &Conditions, right: &Conditions) -> bool {
    left.iter()
        .all(|(key, holds)| right.iter().all(|(other, so)| other != key || so == holds))
}

fn both(left: &Conditions, right: &Conditions) -> Conditions {
    let mut all = left.clone();
    all.extend(right.iter().filter(|each| !left.contains(each)).cloned());
    all
}

fn product(left: Vec<Alt>, right: &[Alt]) -> Vec<Alt> {
    let mut found = Vec::new();
    for first in &left {
        for second in right
            .iter()
            .filter(|second| agree(&first.conditions, &second.conditions))
        {
            let mut parts = first.parts.clone();
            parts.extend(second.parts.iter().cloned());
            found.push(Alt {
                parts,
                conditions: both(&first.conditions, &second.conditions),
            });
        }
    }
    found
}

fn renamed(mut alternatives: Vec<Alt>, to: &str) -> Vec<Alt> {
    for alternative in &mut alternatives {
        if let [Part::Value { name, .. }] = alternative.parts.as_mut_slice() {
            *name = to.to_string();
        }
    }
    alternatives
}

impl Texts<'_> {
    pub fn eval(&self, at: &At, env: Option<&Env>) -> Vec<Alt> {
        self.read(at, env, 0)
    }

    fn read(&self, at: &At, env: Option<&Env>, depth: usize) -> Vec<Alt> {
        if depth > MAX_DEPTH {
            return value("");
        }
        let next = |inner: &At| self.read(inner, env, depth + 1);
        match &at.value {
            Expr::Str(text) => one(Part::Text(text.clone())),
            Expr::Nothing => Vec::new(),
            Expr::Join(parts) => self.join(at, parts, env, depth),
            Expr::Choice(choice) => self.choice(at, choice, env, depth),
            Expr::Either(first, second) => {
                let found = next(&at.with(first));
                match found.as_slice() {
                    [] => next(&at.with(second)),
                    all if all.iter().all(|alt| matches!(alt.parts.as_slice(), [Part::Text(_)])) => found,
                    _ => value(""),
                }
            }
            Expr::Var(index) => {
                let binding = &at.module.bindings[*index];
                match binding.is_changed || matches!(binding.value, Expr::Unknown) {
                    true => value(&binding.name),
                    false => renamed(next(&at.with(&binding.value)), &binding.name),
                }
            }
            Expr::Param(function, index) => {
                let name = at.module.functions[*function]
                    .params
                    .get(*index)
                    .map_or("", |param| param.0.as_str());
                match env.filter(|env| env.function == *function && env.path == at.module.path) {
                    Some(env) => match env.args.get(*index) {
                        Some(argument) => self.read(&At::new(&env.caller, argument), None, depth + 1),
                        None => {
                            let default = at.module.functions[*function].params.get(*index);
                            next(&at.with(default.and_then(|param| param.1.as_ref()).unwrap_or(&Expr::Nothing)))
                        }
                    },
                    None => value(name),
                }
            }
            Expr::Import(_, name) => {
                let found = self.modules.resolve(at, env);
                match found.value {
                    Expr::Import(..) => value(name),
                    _ => next(&found),
                }
            }
            Expr::Member(object, name) => self.member(at, object, name, env, depth),
            Expr::Call(callee, args) => self.call(at, callee, args, env, depth),
            Expr::New(callee, args) if matches!(&**callee, Expr::Global(url) if url == "URL") => {
                let base = args.get(1).map(|base| next(&at.with(base)));
                let is_own = |alt: &Alt| alt.parts.first() == Some(&Part::Origin);
                match base {
                    Some(base) if base.iter().all(is_own) && !base.is_empty() || self.is_page(at, args.get(1)) => {
                        args.first().map_or_else(Vec::new, |address| next(&at.with(address)))
                    }
                    _ => value(""),
                }
            }
            Expr::Global(name) => value(name),
            _ => value(""),
        }
    }

    fn is_page(&self, at: &At, base: Option<&Expr>) -> bool {
        let found = base.map(|base| self.modules.resolve(&at.with(base), None));
        let Some(Expr::Member(of, name)) = found.as_ref().map(|found| &found.value) else {
            return false;
        };
        let is = |value: &Expr, global: &str| matches!(value, Expr::Global(found) if found == global);
        name == "href"
            && (is(of, "location")
                || matches!(&**of, Expr::Member(window, l) if l == "location" && is(window, "window")))
    }

    fn join(&self, at: &At, parts: &[Expr], env: Option<&Env>, depth: usize) -> Vec<Alt> {
        let mut found = vec![Alt::default()];
        for part in parts {
            let mut each = self.read(&at.with(part), env, depth + 1);
            if each.is_empty() {
                each = value("");
            }
            found = product(found, &each);
            if found.len() > MAX_ALTERNATIVES {
                return value("");
            }
        }
        found
    }

    fn choice(&self, at: &At, choice: &Choice, env: Option<&Env>, depth: usize) -> Vec<Alt> {
        let mut found = Vec::new();
        for (branch, condition) in self.branches(at, choice, env) {
            for alt in self.read(&at.with(branch), env, depth + 1) {
                if agree(&alt.conditions, &condition) {
                    found.push(Alt {
                        parts: alt.parts,
                        conditions: both(&alt.conditions, &condition),
                    });
                }
            }
        }
        found
    }

    pub fn branches<'c>(&self, at: &At, choice: &'c Choice, env: Option<&Env>) -> Vec<(&'c Expr, Conditions)> {
        let taken = self.modules.taken(at, choice, env);
        let by_caller =
            env.is_some_and(|env| env.path == at.module.path && uses(&at.module, &choice.tested, env.function, 0));
        let key = if by_caller {
            format!("?{}", choice.test)
        } else {
            choice.test.clone()
        };
        match taken {
            Some(true) => vec![(&choice.then, Vec::new())],
            Some(false) => vec![(&choice.otherwise, Vec::new())],
            None => vec![
                (&choice.then, vec![(key.clone(), !choice.is_negated)]),
                (&choice.otherwise, vec![(key, choice.is_negated)]),
            ],
        }
    }

    fn member(&self, at: &At, object: &Expr, name: &str, env: Option<&Env>, depth: usize) -> Vec<Alt> {
        let of = self.modules.resolve(&at.with(object), env);
        let is = |value: &Expr, global: &str| matches!(value, Expr::Global(found) if found == global);
        let is_location = is(&of.value, "location")
            || matches!(&of.value, Expr::Member(window, location)
                if location == "location" && is(window, "window"));
        match name {
            "origin" if is_location => return one(Part::Origin),
            "href" if matches!(of.value, Expr::New(..)) => return self.read(&of, env, depth + 1),
            _ => {}
        }
        let found = self.modules.resolve(at, env);
        match found.value {
            Expr::Member(..) => value(name),
            _ => renamed(self.read(&found, env, depth + 1), name),
        }
    }

    fn call(&self, at: &At, callee: &Expr, args: &[Expr], env: Option<&Env>, depth: usize) -> Vec<Alt> {
        let read = |inner: &Expr| self.read(&at.with(inner), env, depth + 1);
        match callee {
            Expr::Member(object, name) if name == "toString" => read(object),
            Expr::Global(name) if matches!(name.as_str(), "String" | "encodeURIComponent") => {
                let inner = args.first().map(read).unwrap_or_default();
                let called = match inner.first().map(|alt| alt.parts.as_slice()) {
                    Some([Part::Value { name, .. }]) => name.clone(),
                    Some([Part::Text(text)]) => return one(Part::Text(text.clone())),
                    _ => String::new(),
                };
                one(Part::Value {
                    name: called,
                    is_single: name == "encodeURIComponent",
                })
            }
            _ => value(""),
        }
    }

    pub fn joined(&self, base: &At, env: Option<&Env>, addresses: Vec<Alt>) -> Vec<Alt> {
        let bases = self.eval(base, env);
        if bases.is_empty() {
            return addresses;
        }
        let mut found = Vec::new();
        for base in &bases {
            for address in addresses
                .iter()
                .filter(|address| agree(&base.conditions, &address.conditions))
            {
                let mut address = address.clone();
                if let Some(Part::Text(text)) = address.parts.first_mut() {
                    if text.contains("://") {
                        found.push(address);
                        continue;
                    }
                    *text = text.trim_start_matches('/').to_string();
                }
                let mut parts = base.parts.clone();
                match parts.last_mut() {
                    Some(Part::Text(text)) => *text = format!("{}/", text.trim_end_matches('/')),
                    _ => parts.push(Part::Text("/".into())),
                }
                parts.extend(address.parts);
                found.push(Alt {
                    parts,
                    conditions: both(&base.conditions, &address.conditions),
                });
            }
        }
        found
    }
}

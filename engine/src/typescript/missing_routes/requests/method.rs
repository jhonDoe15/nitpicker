use super::text::agree;
use super::{Conditions, Part, Texts};
use crate::typescript::missing_routes::code::{At, Env, Expr, Prop};

#[derive(Clone, Debug, PartialEq)]
pub enum Method {
    Named(String),
    Unknown,
}

type Found = Vec<(Option<Method>, Conditions)>;

fn unknown() -> Found {
    vec![(Some(Method::Unknown), Vec::new())]
}

impl Texts<'_> {
    pub fn named(&self, at: &At, env: Option<&Env>) -> Vec<(Method, Conditions)> {
        let found = self.eval(at, env);
        if found.is_empty() {
            return vec![(Method::Named("GET".into()), Vec::new())];
        }
        let name = |parts: &[Part]| match parts {
            [Part::Text(name)] => Method::Named(name.clone()),
            _ => Method::Unknown,
        };
        found
            .into_iter()
            .map(|alt| (name(&alt.parts), alt.conditions))
            .collect()
    }

    pub fn methods(&self, init: &At, env: Option<&Env>) -> Vec<(Method, Conditions)> {
        let found = self.settled(init, env, vec![(None, Vec::new())], 0);
        let get = || Method::Named("GET".into());
        found
            .into_iter()
            .map(|(method, conditions)| (method.unwrap_or_else(get), conditions))
            .collect()
    }

    fn settled(&self, at: &At, env: Option<&Env>, before: Found, depth: usize) -> Found {
        let found = self.modules.resolve(at, env);
        match &found.value {
            _ if depth > 6 => unknown(),
            Expr::Nothing => before,
            Expr::Object(props) => {
                let mut now = before;
                for prop in props {
                    now = match prop {
                        Prop::Pair(key, value) if key == "method" => self.set(&found.with(value), env, &now),
                        Prop::Pair(..) => now,
                        Prop::Spread(value) => self.settled(&found.with(value), env, now, depth + 1),
                        Prop::Computed => unknown(),
                    };
                }
                now
            }
            Expr::Choice(choice) => {
                let mut all = Vec::new();
                for (branch, condition) in self.branches(&found, choice, env) {
                    for (method, mut conditions) in self.settled(&found.with(branch), env, before.clone(), depth + 1) {
                        if agree(&conditions, &condition) {
                            conditions.extend(condition.clone());
                            all.push((method, conditions));
                        }
                    }
                }
                all
            }
            _ => unknown(),
        }
    }

    fn set(&self, value: &At, env: Option<&Env>, before: &Found) -> Found {
        let mut all = Vec::new();
        for (method, conditions) in self.named(value, env) {
            for (_, held) in before.iter().filter(|(_, held)| agree(held, &conditions)) {
                let mut both = held.clone();
                both.extend(conditions.iter().cloned());
                all.push((Some(method.clone()), both));
            }
        }
        all
    }
}

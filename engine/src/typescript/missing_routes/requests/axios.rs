use super::clients::{Instance, axios_instance};
use super::{Conditions, Method, Reader, Request};
use crate::typescript::missing_routes::code::{At, Call, Env, Expr, Module, Modules, Prop};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Default)]
pub struct Changed {
    everything: bool,
    instances: HashSet<(PathBuf, usize)>,
}

impl Changed {
    pub fn add(&mut self, instance: Option<Option<Instance>>) {
        match instance {
            Some(Some(instance)) => {
                self.instances.insert(instance.key);
            }
            Some(None) => self.everything = true,
            None => {}
        }
    }

    pub fn intercepted(&mut self, modules: &Modules, module: &Rc<Module>, call: &Call) {
        let Expr::Member(request, used) = &call.callee else {
            return;
        };
        let Expr::Member(interceptors, side) = &**request else {
            return;
        };
        let Expr::Member(instance, name) = &**interceptors else {
            return;
        };
        if used != "use" || side != "request" || name != "interceptors" {
            return;
        }
        let change = call
            .args
            .first()
            .map(|change| modules.resolve(&At::new(module, change), None));
        let is_harmless = change.is_some_and(|change| match change.value {
            Expr::Function(function) => !change.module.functions[function].changes_requests,
            _ => false,
        });
        if !is_harmless {
            let at = At::new(module, instance);
            self.everything |= matches!(modules.resolve(&at, None).value, Expr::Param(..));
            self.add(axios_instance(modules, &at, None));
        }
    }
}

#[derive(Default)]
struct Settings {
    url: Option<At>,
    method: Option<At>,
    base: Option<At>,
}

impl Reader<'_> {
    fn settings(&self, at: &At, env: Option<&Env>, into: &mut Settings, depth: usize) -> Option<()> {
        let found = self.modules.resolve(at, env);
        match &found.value {
            Expr::Nothing => Some(()),
            Expr::Object(props) if depth < 4 => {
                for prop in props {
                    match prop {
                        Prop::Pair(key, value) => match key.as_str() {
                            "url" => into.url = Some(found.with(value)),
                            "method" => into.method = Some(found.with(value)),
                            "baseURL" => into.base = Some(found.with(value)),
                            "adapter" => return None,
                            _ => {}
                        },
                        Prop::Spread(value) => self.settings(&found.with(value), env, into, depth + 1)?,
                        Prop::Computed => return None,
                    }
                }
                Some(())
            }
            _ => None,
        }
    }

    pub(super) fn axios(
        &self,
        args: &[At],
        env: Option<&Env>,
        verb: Option<&str>,
        instance: Option<Instance>,
    ) -> Option<Request> {
        if self.changed.everything
            || instance
                .as_ref()
                .is_some_and(|it| self.changed.instances.contains(&it.key))
        {
            return None;
        }
        let mut settings = Settings::default();
        if let Some(instance) = &instance {
            self.settings(&instance.settings, None, &mut settings, 0)?;
        }
        let first = args.first()?;
        let is_settings =
            matches!(verb, Some("request") | None) && matches!(self.modules.resolve(first, env).value, Expr::Object(_));
        let at = match verb {
            _ if is_settings => 0,
            Some("post" | "put" | "patch") => 2,
            _ => 1,
        };
        if let Some(given) = args.get(at) {
            self.settings(given, env, &mut settings, 0)?;
        }
        let address = if is_settings {
            settings.url.clone()?
        } else {
            first.clone()
        };
        let mut addresses = self.texts().eval(&address, env);
        if let Some(base) = &settings.base {
            addresses = self.texts().joined(base, env, addresses);
        }
        let methods: Vec<(Method, Conditions)> = match verb {
            Some("request") | None => match &settings.method {
                Some(method) => self.texts().named(method, env),
                None => vec![(Method::Named("GET".into()), Vec::new())],
            },
            Some(verb) => vec![(Method::Named(verb.into()), Vec::new())],
        };
        let upper = |(method, conditions)| match method {
            Method::Named(name) => (Method::Named(str::to_ascii_uppercase(&name)), conditions),
            Method::Unknown => (Method::Unknown, conditions),
        };
        Some(Request {
            addresses,
            methods: methods.into_iter().map(upper).collect(),
            is_fetch: false,
        })
    }
}

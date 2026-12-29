use super::{Choice, Expr, Module, Prop};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const MAX_STEPS: usize = 24;

#[derive(Clone)]
pub struct At {
    pub module: Rc<Module>,
    pub value: Expr,
    pub through: Option<(PathBuf, usize)>,
}

pub struct Env {
    pub path: PathBuf,
    pub function: usize,
    pub args: Vec<Expr>,
    pub caller: Rc<Module>,
}

#[derive(Default)]
pub struct Modules {
    loaded: RefCell<HashMap<PathBuf, Option<Rc<Module>>>>,
}

impl At {
    pub fn new(module: &Rc<Module>, value: &Expr) -> At {
        At {
            module: module.clone(),
            value: value.clone(),
            through: None,
        }
    }

    pub fn with(&self, value: &Expr) -> At {
        At::new(&self.module, value)
    }
}

impl Modules {
    pub fn add(&self, module: Module) -> Rc<Module> {
        let module = Rc::new(module);
        self.loaded
            .borrow_mut()
            .insert(module.path.clone(), Some(module.clone()));
        module
    }

    pub fn load(&self, path: &Path) -> Option<Rc<Module>> {
        if let Some(known) = self.loaded.borrow().get(path) {
            return known.clone();
        }
        let name = path.to_string_lossy().into_owned();
        let read = crate::engine::guard::file(super::super::COMMAND, &name, || super::lower(path));
        let read = read.ok().flatten().map(Rc::new);
        self.loaded.borrow_mut().insert(path.to_path_buf(), read.clone());
        read
    }

    pub fn followed(&self, source: &str, from: &Module) -> Option<Rc<Module>> {
        let file = crate::typescript::resolve::Modules::shared().followed(source, &from.path)?;
        self.load(&file)
    }

    pub fn exported(&self, module: &Rc<Module>, name: &str, depth: usize) -> Option<At> {
        if let Some((_, value)) = module.exports.iter().find(|(exported, _)| exported == name) {
            return Some(At::new(module, value));
        }
        let mut stars = module.stars.iter().filter(|_| depth < 8 && name != "default");
        stars.find_map(|source| self.exported(&self.followed(source, module)?, name, depth + 1))
    }

    fn step(&self, at: &At, env: Option<&Env>, depth: usize) -> Option<At> {
        match &at.value {
            Expr::Var(index) => {
                let binding = &at.module.bindings[*index];
                let known = !binding.is_changed && !matches!(binding.value, Expr::Unknown);
                let through = Some((at.module.path.clone(), *index));
                known.then(|| At {
                    through,
                    ..at.with(&binding.value)
                })
            }
            Expr::Import(source, name) => {
                let module = self.followed(source, &at.module)?;
                let found = self.exported(&module, name, 0)?;
                Some(found)
            }
            Expr::Param(function, index) => {
                let env = env.filter(|env| env.function == *function && env.path == at.module.path)?;
                match env.args.get(*index) {
                    Some(argument) => Some(At::new(&env.caller, argument)),
                    None => {
                        let default = at.module.functions[*function].params.get(*index)?.1.as_ref();
                        Some(at.with(default.unwrap_or(&Expr::Nothing)))
                    }
                }
            }
            Expr::Member(object, name) => self.member(&at.with(object), name, env, depth + 1),
            _ => None,
        }
    }

    fn member(&self, object: &At, name: &str, env: Option<&Env>, depth: usize) -> Option<At> {
        let object = self.resolve_at(object, env, depth);
        match &object.value {
            Expr::Object(props) => {
                for prop in props.iter().rev() {
                    match prop {
                        Prop::Pair(key, value) if key == name => return Some(object.with(value)),
                        Prop::Pair(..) => {}
                        _ => return None,
                    }
                }
                Some(object.with(&Expr::Nothing))
            }
            Expr::Nothing => Some(object.with(&Expr::Nothing)),
            Expr::Global(global) if matches!(global.as_str(), "window" | "globalThis" | "self") => {
                Some(object.with(&Expr::Global(name.to_string())))
            }
            Expr::Import(source, whole) if whole == "*" => {
                let module = self.followed(source, &object.module)?;
                self.exported(&module, name, 0)
            }
            _ => None,
        }
    }

    fn resolve_at(&self, at: &At, env: Option<&Env>, depth: usize) -> At {
        let mut found = at.clone();
        for _ in depth..MAX_STEPS {
            match self.step(&found, env, depth) {
                Some(next) => found = next,
                None => break,
            }
        }
        found
    }

    pub fn resolve(&self, at: &At, env: Option<&Env>) -> At {
        self.resolve_at(at, env, 0)
    }

    /// Whether `then` is the branch that is taken, when what is tested settles it.
    pub fn taken(&self, at: &At, choice: &Choice, env: Option<&Env>) -> Option<bool> {
        let found = self.resolve(&at.with(&choice.tested), env);
        let holds = match &found.value {
            Expr::Nothing => choice.asks_absence,
            Expr::Str(text) => !choice.asks_absence && !text.is_empty(),
            Expr::Object(_) | Expr::Array(_) | Expr::Function(_) | Expr::Join(_) => !choice.asks_absence,
            _ => return None,
        };
        Some(holds != choice.is_negated)
    }
}

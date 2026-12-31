//! What a name stands for: a local, a declaration of the module, or an import.
use super::Machine;
use crate::typescript::lost_updates::ir::{Kind, Pattern, Stmt};
use crate::typescript::lost_updates::value::Value;
use std::collections::HashMap;

fn binds(pattern: &Pattern, name: &str) -> bool {
    match pattern {
        Pattern::Name(known) => known == name,
        Pattern::Object(fields, rest) => {
            fields.iter().any(|(_, inner)| binds(inner, name)) || rest.as_deref() == Some(name)
        }
        Pattern::Array(items) => items.iter().flatten().any(|inner| binds(inner, name)),
    }
}

impl Machine<'_> {
    pub fn lookup(&mut self, name: &str) -> Value {
        if let Some(found) = self.scopes.iter().rev().find_map(|scope| scope.get(name)) {
            return found.clone();
        }
        let file = self.file;
        self.top_level(file, name, 0)
            .unwrap_or_else(|| Value::Package("".into(), name.into()))
    }

    pub fn assign_name(&mut self, name: &str, value: Value) {
        match self.scopes.iter_mut().rev().find(|scope| scope.contains_key(name)) {
            Some(scope) => {
                scope.insert(name.to_string(), value);
            }
            None => {
                if let Some(scope) = self.scopes.last_mut() {
                    scope.insert(name.to_string(), value);
                }
            }
        }
    }

    /// A name declared or imported at the top of a file.
    fn top_level(&mut self, file: usize, name: &str, hops: usize) -> Option<Value> {
        let key = (file, name.to_string());
        if let Some(found) = self.modules.get(&key) {
            return Some(found.clone());
        }
        let project = self.project;
        let module = &project.modules[file];
        if let Some(import) = module.imports.iter().find(|import| import.local == name) {
            let value = match project.imported(file, &import.source) {
                Some(target) => match &import.name {
                    Some(imported) => self.exported(target, imported, hops + 1),
                    None => self.namespace(target, hops + 1),
                },
                None => {
                    let named = import.name.as_deref().unwrap_or("*");
                    Value::Package(import.source.as_str().into(), named.into())
                }
            };
            self.modules.insert(key, value.clone());
            return Some(value);
        }
        let statement = module.body.iter().find(|statement| match statement {
            Stmt::Let(pattern, _) => binds(pattern, name),
            Stmt::Function(known, _) => known == name,
            Stmt::Class(class) => class.name == name,
            _ => false,
        })?;
        self.modules.insert(key.clone(), Value::Unknown);
        let saved_scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        let saved_file = std::mem::replace(&mut self.file, file);
        let saved_this = std::mem::take(&mut self.this);
        let saved = (self.ambient.take(), std::mem::take(&mut self.locked), self.depth);
        self.depth += 1;
        let value = match statement {
            Stmt::Let(pattern, value) if self.depth < 8 => {
                let value = value.as_ref().map(|value| self.eval(value)).unwrap_or_default();
                self.bind(pattern, value);
                self.scopes[0].get(name).cloned().unwrap_or_default()
            }
            Stmt::Function(_, function) => {
                self.scopes = Vec::new();
                self.closure(function.clone())
            }
            Stmt::Class(class) => Value::Class(file, class.clone()),
            _ => Value::Unknown,
        };
        (self.ambient, self.locked, self.depth) = saved;
        self.scopes = saved_scopes;
        self.file = saved_file;
        self.this = saved_this;
        self.modules.insert(key, value.clone());
        Some(value)
    }

    pub fn exported(&mut self, file: usize, name: &str, hops: usize) -> Value {
        if hops > 8 {
            return Value::Unknown;
        }
        let project = self.project;
        let module = &project.modules[file];
        if let Some((_, local)) = module.exports.iter().find(|(exported, _)| exported == name) {
            return self.top_level(file, local, hops).unwrap_or_default();
        }
        for (exported, imported, source) in &module.re_exports {
            let wanted = match exported {
                Some(exported) if exported == name => imported.as_deref().unwrap_or(name),
                None => name,
                _ => continue,
            };
            if let Some(target) = project.imported(file, source) {
                let found = self.exported(target, wanted, hops + 1);
                if !matches!(found, Value::Unknown) {
                    return found;
                }
            }
        }
        self.top_level(file, name, hops).unwrap_or_default()
    }

    fn namespace(&mut self, file: usize, hops: usize) -> Value {
        let project = self.project;
        let names: Vec<&str> = project.modules[file]
            .exports
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let items = names.into_iter().map(|name| (name, self.exported(file, name, hops)));
        let items: Vec<_> = items.collect();
        Value::object(items)
    }

    /// Whether any module declares a model of this name, as the signed-in user of a request needs.
    pub fn model_named(&mut self, name: &str) -> Value {
        let project = self.project;
        for (file, module) in project.modules.iter().enumerate() {
            let declared = module.body.iter().any(|statement| match statement {
                Stmt::Let(Pattern::Name(known), Some(value)) => known == name && matches!(value.kind, Kind::Call(..)),
                _ => false,
            });
            if declared && let Some(value @ Value::Handle(..)) = self.top_level(file, name, 0) {
                return value;
            }
        }
        Value::Unknown
    }
}

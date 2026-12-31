//! The declared types by name, and which one a name means at a place.
use super::{Kind, Type};
use rustc_hash::FxHashMap;

pub struct Index<'t, 'a> {
    pub types: &'t [Type<'a>],
    by_name: FxHashMap<&'a str, Vec<usize>>,
}

/// Whether a type can name `declared` because it lies in the same type or in one around it.
fn is_enclosing(declared: &Type, from: &Type) -> bool {
    let scope = &declared.scope;
    let around = |inner: &str| {
        inner
            .strip_prefix(scope.as_str())
            .is_some_and(|rest| rest.starts_with('.'))
    };
    *scope != declared.file.package && (*scope == from.path() || *scope == from.scope || around(&from.scope))
}

impl<'t, 'a> Index<'t, 'a> {
    pub fn new(types: &'t [Type<'a>]) -> Index<'t, 'a> {
        let mut by_name: FxHashMap<&str, Vec<usize>> = FxHashMap::default();
        for (at, declared) in types.iter().enumerate() {
            by_name.entry(declared.name).or_default().push(at);
        }
        Index { types, by_name }
    }

    fn named(&self, name: &str) -> &[usize] {
        self.by_name.get(name).map_or(&[], Vec::as_slice)
    }

    /// The type a single import names; the asking type itself when the sources do not declare it.
    fn imported(&self, name: &str, from: usize) -> Option<usize> {
        let imports = &self.types[from].file.imports;
        let mut paths = imports
            .iter()
            .filter(|path| path.strip_suffix(name).is_some_and(|scope| scope.ends_with('.')))
            .peekable();
        paths.peek()?;
        let paths: Vec<&String> = paths.collect();
        let declared = self
            .named(name)
            .iter()
            .find(|at| paths.contains(&&self.types[**at].path()));
        Some(declared.copied().unwrap_or(from))
    }

    fn simple(&self, name: &str, from: usize) -> Option<usize> {
        let asking = &self.types[from];
        let only = |matches: &dyn Fn(&Type) -> bool| {
            let mut found = self.named(name).iter().filter(|at| matches(&self.types[**at]));
            found.next().map(|first| (*first, found.next().is_some()))
        };
        let (found, several) = only(&|declared| is_enclosing(declared, asking))
            .or_else(|| self.imported(name, from).map(|at| (at, false)))
            .or_else(|| {
                only(&|declared| {
                    declared.file.package == asking.file.package && declared.scope == declared.file.package
                })
            })
            .or_else(|| {
                only(&|declared| {
                    let imports = &asking.file.imports;
                    imports
                        .iter()
                        .any(|path| path.strip_suffix(".*") == Some(&declared.scope))
                })
            })?;
        (!several && found != from).then_some(found)
    }

    fn qualified(&self, name: &str, from: usize) -> Option<usize> {
        let last = name.rsplit('.').next().unwrap_or(name);
        let mut exact = self
            .named(last)
            .iter()
            .copied()
            .filter(|at| self.types[*at].path() == name);
        if let Some(found) = exact.next() {
            return exact.next().is_none().then_some(found);
        }
        let mut parts = name.split('.');
        let mut current = self.simple(parts.next()?, from)?;
        for part in parts {
            let outer = self.types[current].path();
            current = *self.named(part).iter().find(|at| self.types[**at].scope == outer)?;
        }
        Some(current)
    }

    /// The type that a name means in the type `from`.
    pub fn resolve(&self, name: &str, from: usize) -> Option<usize> {
        if name.contains('.') {
            self.qualified(name, from)
        } else {
            self.simple(name, from)
        }
    }

    pub fn superclass(&self, of: usize) -> Option<usize> {
        self.resolve(self.types[of].superclass.as_deref()?, of)
    }

    /// The interfaces that a type names, as far as the sources declare them.
    pub fn interfaces(&self, of: usize) -> impl Iterator<Item = usize> + '_ {
        self.types[of]
            .interfaces
            .iter()
            .filter_map(move |name| self.resolve(name, of))
    }

    /// A class and the classes it extends, as far as the sources declare them.
    pub fn class_chain(&self, of: usize) -> Vec<usize> {
        let mut chain = vec![of];
        let mut last = of;
        while let Some(parent) = self.superclass(last) {
            if self.types[parent].kind != Kind::Class || chain.contains(&parent) {
                break;
            }
            chain.push(parent);
            last = parent;
        }
        chain
    }
}

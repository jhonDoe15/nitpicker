//! How PMD writes a type of the type model.
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{OBJECT, Type, flag};

/// How PMD's `TypePrettyPrint` writes a type: simple or binary class names, `Outer#Inner` for inner classes, and the
/// bounds of type variables once a generic declaration was written.
pub struct TypePrinter<'i> {
    pub index: &'i TypeIndex,
    pub qualify: bool,
    pub bounds: Option<bool>,
    /// Type variables in scope and their bound as PMD writes it; `None` for an `Object` bound.
    pub known: Vec<(String, Option<String>)>,
    /// The type arguments of the outer class, for the next inner class printed.
    pub outer: Vec<Type>,
    /// Classes around the printed code: an inner class of one of them written without its outer class has the outer
    /// class's own type variables, as PMD's implicit enclosing type.
    pub implicit: Vec<String>,
}

impl<'i> TypePrinter<'i> {
    pub fn new(index: &'i TypeIndex, qualify: bool) -> Self {
        TypePrinter {
            index,
            qualify,
            bounds: None,
            known: Vec::new(),
            outer: Vec::new(),
            implicit: Vec::new(),
        }
    }

    fn outer(&self, name: &str) -> Option<String> {
        if let Some((outer, _)) = name.rsplit_once('$') {
            return Some(outer.to_string());
        }
        let (outer, _) = name.rsplit_once('.')?;
        self.index.get(outer).is_some().then(|| outer.to_string())
    }

    pub fn inner(&self, name: &str) -> Option<String> {
        let outer = self.outer(name)?;
        let info = self.index.get(name)?;
        let in_interface = self.index.get(&outer).is_some_and(|outer| outer.is_interface);
        let implicit =
            in_interface || info.is_interface || info.flags & (flag::STATIC | flag::ENUM | flag::RECORD) != 0;
        (!implicit).then_some(outer)
    }

    /// The simple name of a class; a local class (`Outer.1Local`) without the number the type model gives it.
    pub fn simple(name: &str) -> &str {
        let tail = name.rsplit('.').next().unwrap_or(name);
        let tail = tail.rsplit('$').next().unwrap_or(tail);
        Some(tail.trim_start_matches(|c: char| c.is_ascii_digit()))
            .filter(|local| !local.is_empty())
            .unwrap_or(tail)
    }

    pub fn class(&mut self, name: &str, arguments: &[Type], out: &mut String) {
        if let Some(outer) = self.inner(name) {
            let mut given = std::mem::take(&mut self.outer);
            if given.is_empty() && self.implicit.contains(&outer) {
                given = self.variables_of(&outer);
            }
            self.class(&outer, &given, out);
            out.push('#');
            out.push_str(Self::simple(name));
        } else if self.qualify {
            match self.outer(name) {
                Some(outer) => {
                    self.class(&outer, &[], out);
                    out.push('$');
                    out.push_str(Self::simple(name));
                }
                None => out.push_str(name),
            }
        } else {
            out.push_str(Self::simple(name));
        }
        self.list(arguments, "<", ">", false, out);
    }

    fn variables_of(&self, name: &str) -> Vec<Type> {
        self.index.get(name).map_or_default(|info| {
            info.type_parameters
                .iter()
                .map(|(name, _)| Type::Variable(name.clone()))
                .collect()
        })
    }

    /// A generic class as its declaration writes it: its type variables, and those of the outer classes of an inner
    /// class.
    pub fn declared(&mut self, name: &str, out: &mut String) {
        match self.inner(name) {
            Some(outer) => {
                self.declared(&outer, out);
                out.push('#');
                out.push_str(Self::simple(name));
            }
            None if self.qualify => self.class(name, &[], out),
            None => out.push_str(Self::simple(name)),
        }
        let own = self.variables_of(name);
        self.list(&own, "<", ">", false, out);
    }

    pub fn list(&mut self, items: &[Type], open: &str, close: &str, varargs: bool, out: &mut String) {
        if items.is_empty() {
            return;
        }
        out.push_str(open);
        for (at, item) in items.iter().enumerate() {
            if at > 0 {
                out.push_str(", ");
            }
            self.kind(item, varargs && at + 1 == items.len(), out);
        }
        out.push_str(close);
    }

    pub fn variable(&mut self, name: &str, out: &mut String) {
        out.push_str(name);
        let bound = self
            .known
            .iter()
            .rev()
            .find(|(known, _)| known == name)
            .and_then(|(_, bound)| bound.clone());
        if self.bounds == Some(true)
            && let Some(bound) = bound
        {
            out.push_str(" extends ");
            out.push_str(&bound);
        }
    }

    /// A bound as PMD writes it: type variables inside it without their own bounds.
    pub fn bound(&mut self, bound: &Type) -> Option<String> {
        if bound.name() == OBJECT {
            return None;
        }
        let saved = self.bounds.replace(false);
        let mut out = String::new();
        self.kind(bound, false, &mut out);
        self.bounds = saved;
        Some(out)
    }

    pub fn kind(&mut self, kind: &Type, varargs: bool, out: &mut String) {
        match kind {
            Type::Class(name, arguments) => self.class(name, arguments, out),
            Type::Array(element) => {
                self.kind(element, false, out);
                out.push_str(if varargs { "..." } else { "[]" });
            }
            Type::Wildcard => out.push('?'),
            Type::Bounded(lower, bound) => {
                out.push_str(if *lower { "? super " } else { "? extends " });
                self.kind(bound, false, out);
            }
            Type::Variable(name) => self.variable(name, out),
            other => out.push_str(&other.name()),
        }
    }
}

//! Which method of the project a call reaches.
use super::classes::{Class, Declared, declared_in, is_eligible};
use super::{Model, Project};
use crate::java::review::source::{At, Source, Span};

/// A class as the place of its file and its place in it.
pub type ClassId = (usize, usize);

/// A method that a call reaches, with its overloads of as many parameters.
#[derive(Clone, Copy)]
pub struct Target<'p> {
    pub class: ClassId,
    /// The first of the overloads in its class.
    pub method: usize,
    pub name: &'p str,
    /// The same for a class that stands in two folders.
    pub key: (&'p str, &'p str, usize),
}

/// A method of a file whose calls are read.
pub struct Scope<'p, 'a> {
    pub project: &'p Project<'a>,
    pub file: usize,
    pub body: Span,
    declared: Vec<Declared<'a>>,
}

/// A call whose class is known.
pub struct Resolved {
    pub class: ClassId,
    pub name: At,
    /// Where the receiver starts.
    pub start: At,
    pub close: At,
    pub count: usize,
}

fn is_no_call(text: &str) -> bool {
    matches!(
        text,
        "if" | "for"
            | "while"
            | "switch"
            | "catch"
            | "synchronized"
            | "try"
            | "return"
            | "new"
            | "throw"
            | "assert"
            | "super"
            | "this"
    )
}

fn is_call(source: &Source, index: At) -> bool {
    source.is_name(index)
        && source.text(index + 1) == "("
        && source.partner(index + 1) >= 0
        && !is_no_call(source.text(index))
        && !matches!(source.text(index - 1), "new" | "::")
}

fn is_visible(model: &Model, class: &Class, same_file: bool) -> bool {
    let (outer, _) = class.qualified.rsplit_once('.').unwrap_or_default();
    let mut explicit = model
        .imports
        .iter()
        .filter(|import| import.rsplit_once('.').is_some_and(|(_, name)| name == class.name))
        .peekable();
    if explicit.peek().is_some() {
        return explicit.any(|import| *import == class.qualified);
    }
    let packaged = !outer.is_empty();
    same_file
        || (packaged && !class.nested && outer == model.package)
        || (packaged
            && model
                .imports
                .iter()
                .any(|import| import.strip_suffix(".*") == Some(outer)))
}

fn only(mut found: impl Iterator<Item = ClassId>) -> Option<ClassId> {
    found.next().filter(|_| found.next().is_none())
}

impl<'p, 'a> Scope<'p, 'a> {
    pub fn new(project: &'p Project<'a>, file: usize, open: At, body: Span) -> Scope<'p, 'a> {
        Scope {
            project,
            file,
            body,
            declared: declared_in(&project.models[file].main.source, open, body),
        }
    }

    fn model(&self) -> &'p Model<'a> {
        &self.project.models[self.file]
    }

    pub fn source(&self) -> &'p Source<'a> {
        &self.model().main.source
    }

    /// The type of the parameter or variable that a name means before `at`.
    pub fn local_type(&self, name: &str, at: At) -> Option<&'a str> {
        let mut declared = self.declared.iter().rev();
        declared
            .find(|each| each.name == name && each.index < at)
            .map(|each| each.kind)
    }

    fn named(&self, name: &str) -> impl Iterator<Item = ClassId> + 'p {
        self.project.lookup.get(name).into_iter().flatten().copied()
    }

    fn visible_class(&self, name: &str) -> Option<ClassId> {
        let (project, file, model) = (self.project, self.file, self.model());
        only(
            self.named(name)
                .filter(|id| is_visible(model, project.class(*id), id.0 == file)),
        )
    }

    /// The class of a member that a static import names.
    fn imported_class(&self, member: &str) -> Option<ClassId> {
        let owner = self.model().statics.get(member)?;
        let simple = owner.rsplit('.').next()?;
        only(
            self.named(simple)
                .filter(|id| self.project.class(*id).qualified == *owner),
        )
    }

    /// The classes around a token, innermost first.
    fn around(&self, index: At) -> Vec<ClassId> {
        let classes = &self.model().classes;
        let openers = self.source().openers(index);
        openers
            .filter_map(|open| classes.iter().rposition(|class| class.open == open))
            .map(|place| (self.file, place))
            .collect()
    }

    /// The class of a method called without a receiver or on `this`. A class that inherits may hide the methods of
    /// the classes around it.
    fn own_class(&self, index: At, dotted: bool) -> Option<ClassId> {
        let name = self.source().text(index);
        let around = self.around(index);
        let has = |id: &ClassId| self.project.class(*id).methods.iter().any(|method| method.name == name);
        match around.iter().position(has) {
            Some(at) => {
                let hidden = around[..at].iter().any(|id| self.project.class(*id).derived);
                (!hidden).then_some(around[at])
            }
            None if dotted => None,
            None => self.imported_class(name),
        }
    }

    /// The class of what the name before a call holds, or the class that it is.
    fn receiver_class(&self, receiver: &'a str, index: At) -> Option<ClassId> {
        let local = self.local_type(receiver, index);
        let kind = local.or_else(|| {
            let mut classes = self.around(index).into_iter();
            classes.find_map(|id| self.project.class(id).fields.get(receiver).copied())
        });
        self.visible_class(kind.unwrap_or(receiver))
    }

    pub fn resolve(&self, index: At) -> Option<Resolved> {
        let source = self.source();
        if !is_call(source, index) {
            return None;
        }
        let dotted = source.text(index - 1) == ".";
        let longer = source.text(index - 3) == ".";
        let (class, start) = if !dotted {
            (self.own_class(index, false)?, index)
        } else if source.text(index - 2) == "this" && !longer {
            (self.own_class(index, true)?, index - 2)
        } else {
            let field = longer && source.text(index - 4) == "this";
            if !source.is_name(index - 2) || (longer && !field) {
                return None;
            }
            let class = self.receiver_class(source.text(index - 2), index)?;
            (class, if field { index - 4 } else { index - 2 })
        };
        let close = source.partner(index + 1);
        Some(Resolved {
            class,
            name: index,
            start,
            close,
            count: source.split(Span::new(index + 2, close)).len(),
        })
    }

    /// The method that a call reaches, when its overloads agree on whether they can return `null`.
    pub fn target(&self, call: &Resolved) -> Option<Target<'p>> {
        let class = self.project.class(call.class);
        let name = self.source().text(call.name);
        let named = || {
            class
                .methods
                .iter()
                .enumerate()
                .filter(|(_, method)| method.name == name)
        };
        let mut group = named().filter(|(_, method)| method.params.len() == call.count);
        let (first, _) = group.next()?;
        let nullable = class.nullable[first].is_some();
        let agree = group.all(|(at, method)| class.nullable[at].is_some() == nullable && is_eligible(method));
        if !agree || !is_eligible(&class.methods[first]) || named().any(|(_, method)| method.varargs) {
            return None;
        }
        Some(Target {
            class: call.class,
            method: first,
            name,
            key: (&class.qualified, name, call.count),
        })
    }
}

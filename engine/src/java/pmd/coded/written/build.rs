//! Builds the shown form of a type from the source, as PMD's `TypesFromAst`.
use super::super::ctx::{Ctx, TYPE_DECLARATIONS};
use super::super::message::TypePrinter;
use super::{Mark, Shown, ShownClass, mark};
use crate::java::types::model::Type;

pub struct Build<'c, 'm, 'a, 't> {
    pub ctx: &'c Ctx<'m, 'a, 't>,
    pub printer: &'c TypePrinter<'c>,
    pub leftmost: u32,
    pub given: Vec<Mark>,
}

/// A written class type without its type arguments and annotations; nothing when that leaves no plain name.
fn without_arguments(written: &str) -> Option<String> {
    let mut name = String::new();
    let mut depth = 0;
    let words = written.split_whitespace().filter(|word| !word.starts_with('@'));
    for character in words.flat_map(str::chars) {
        match character {
            '<' => depth += 1,
            '>' => depth -= 1,
            _ if depth == 0 => name.push(character),
            _ => {}
        }
    }
    let in_name = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let is_plain = name
        .split('.')
        .all(|part| !part.is_empty() && part.chars().all(in_name));
    is_plain.then_some(name)
}

impl Build<'_, '_, '_, '_> {
    fn marks(&self, node: u32) -> Vec<Mark> {
        let mut marks: Vec<Mark> = self
            .ctx
            .kids_named(node, "Annotation")
            .map(|annotation| mark(self.ctx, annotation))
            .collect();
        if node == self.leftmost {
            marks.extend(self.given.iter().cloned());
        }
        marks
    }

    pub fn node(&self, node: u32) -> Option<Shown> {
        let ctx = self.ctx;
        match ctx.name(node) {
            "ClassType" => self.class(node),
            "PrimitiveType" => Some(Shown::Primitive(ctx.text(node, "Kind"), self.marks(node))),
            "ArrayType" => {
                let element = self.node(ctx.nth(node, 0)?)?;
                let dims = ctx
                    .kid(node, "ArrayDimensions")
                    .map_or_default(|dims| ctx.kids(dims).to_vec());
                Some(self.wrap(element, &dims, true))
            }
            "WildcardType" => {
                let bound = ctx.kids(node).iter().copied().find(|kid| !ctx.is(*kid, "Annotation"));
                let bound = match bound {
                    Some(bound) => Some((ctx.flag(node, "LowerBound"), Box::new(self.node(bound)?))),
                    None => None,
                };
                Some(Shown::Wildcard(bound, self.marks(node)))
            }
            _ => None,
        }
    }

    /// The written dimensions are outermost first, so the last one written is the innermost; `...` makes the
    /// outermost array a varargs one. Dimensions written after a parameter's name lose their annotations.
    pub fn wrap(&self, element: Shown, dims: &[u32], marked: bool) -> Shown {
        let varargs = dims.iter().any(|dim| self.ctx.flag(*dim, "Varargs"));
        let wrapped = dims.iter().rev().fold(element, |kind, dim| {
            Shown::Array(
                Box::new(kind),
                if marked { self.marks(*dim) } else { Vec::new() },
                false,
            )
        });
        match wrapped {
            Shown::Array(element, marks, _) if varargs => Shown::Array(element, marks, true),
            other => other,
        }
    }

    fn class(&self, node: u32) -> Option<Shown> {
        let ctx = self.ctx;
        let marks = self.marks(node);
        let name = match ctx.symbolic_type(node) {
            Some(Type::Variable(name)) => return Some(Shown::Variable(name, marks)),
            Some(Type::Class(name, _)) if !name.contains('&') && ctx.machine.resolver.index.get(&name).is_some() => {
                name
            }
            Some(Type::Class(..)) | None => return self.unresolved(node, marks),
            _ => return None,
        };
        let enclosing = match self.printer.inner(&name) {
            Some(outer) => Some(Box::new(self.enclosing(node, &outer)?)),
            None => None,
        };
        let written = self.arguments(node)?;
        let variables = self.variables(&name);
        let in_raw = matches!(enclosing.as_deref(), Some(Shown::Class(outer)) if outer.raw);
        let lacks_arguments = !in_raw && written.is_empty() && !variables.is_empty();
        let declared = lacks_arguments && enclosing.is_some();
        Some(Shown::Class(ShownClass {
            name,
            arguments: if declared { variables } else { written },
            raw: in_raw || (lacks_arguments && enclosing.is_none()),
            declared,
            enclosing,
            marks,
        }))
    }

    /// The type around an inner class, written or implicit; nothing when the written one is not the class that
    /// declares it.
    fn enclosing(&self, node: u32, outer: &str) -> Option<Shown> {
        let Some(qualifier) = self.ctx.kid(node, "ClassType") else {
            return self.implicit(node, outer);
        };
        self.node(qualifier)
            .filter(|written| matches!(written, Shown::Class(class) if class.name == outer))
    }

    fn arguments(&self, node: u32) -> Option<Vec<Shown>> {
        let ctx = self.ctx;
        let list = ctx
            .kid(node, "TypeArguments")
            .filter(|list| !ctx.flag(*list, "Diamond"));
        let written = list.map_or_default(|list| ctx.kids(list));
        written.iter().map(|argument| self.node(*argument)).collect()
    }

    /// A class neither the sources nor the class path hold: PMD's unresolved class, named as written and printed with
    /// a `*` in front.
    fn unresolved(&self, node: u32, marks: Vec<Mark>) -> Option<Shown> {
        let ctx = self.ctx;
        let name = without_arguments(ctx.source_text(node))?;
        let arguments = self.arguments(node)?;
        let qualifier = ctx.kid(node, "ClassType");
        match qualifier.filter(|qualifier| !self.package_like(*qualifier)) {
            Some(qualifier) => {
                let enclosing = Some(Box::new(self.node(qualifier)?));
                Some(Shown::Unresolved(
                    enclosing,
                    ctx.text(node, "SimpleName"),
                    arguments,
                    marks,
                ))
            }
            None => Some(Shown::Unresolved(None, name, arguments, marks)),
        }
    }

    /// A qualifier PMD reads as a package: a simple name that is neither a known class nor imported by name.
    fn package_like(&self, qualifier: u32) -> bool {
        let ctx = self.ctx;
        if ctx.kid(qualifier, "ClassType").is_some()
            || matches!(
                ctx.symbolic_type(qualifier),
                Some(Type::Class(name, _)) if ctx.machine.resolver.index.get(&name).is_some()
            )
        {
            return false;
        }
        let simple = ctx.text(qualifier, "SimpleName");
        let suffix = format!(".{simple}");
        !ctx.all("ImportDeclaration")
            .iter()
            .any(|import| !ctx.flag(*import, "ImportOnDemand") && ctx.text(*import, "ImportedName").ends_with(&suffix))
    }

    fn variables(&self, name: &str) -> Vec<Shown> {
        let info = self.ctx.machine.resolver.index.get(name);
        info.map_or_default(|info| {
            info.type_parameters
                .iter()
                .map(|(name, _)| Shown::Variable(name.clone(), Vec::new()))
                .collect()
        })
    }

    /// The generic declaration of a class: its own type variables, inside that of its outer class.
    fn declaration(&self, name: &str) -> Shown {
        let variables = self.variables(name);
        let enclosing = self.printer.inner(name).map(|outer| Box::new(self.declaration(&outer)));
        Shown::Class(ShownClass {
            name: name.to_string(),
            enclosing,
            declared: !variables.is_empty(),
            arguments: variables,
            raw: false,
            marks: Vec::new(),
        })
    }

    /// PMD's implicit enclosing type of an inner class written by its simple name: the class around the code, or the
    /// supertype of it that declares the inner class.
    fn implicit(&self, node: u32, outer: &str) -> Option<Shown> {
        let ctx = self.ctx;
        let index = ctx.machine.resolver.index;
        let mut around = ctx.enclosing(node, TYPE_DECLARATIONS);
        while let Some(owner) = around {
            let name = ctx.class_name(owner)?;
            if name == outer {
                return Some(self.declaration(outer));
            }
            if index.is_subtype(&name, outer) && self.printer.inner(outer).is_none() {
                let own = index
                    .get(&name)?
                    .type_parameters
                    .iter()
                    .map(|(name, _)| Type::Variable(name.clone()))
                    .collect();
                let arguments = index.arguments_as(&Type::Class(name, own), outer)?;
                return self.model(&Type::Class(outer.to_string(), arguments));
            }
            around = ctx.enclosing(owner, TYPE_DECLARATIONS).filter(|next| *next != owner);
        }
        None
    }

    fn model(&self, kind: &Type) -> Option<Shown> {
        let index = self.ctx.machine.resolver.index;
        Some(match kind {
            Type::Class(name, given) if self.printer.inner(name).is_none() && index.get(name).is_some() => {
                let arguments = given
                    .iter()
                    .map(|given| self.model(given))
                    .collect::<Option<Vec<_>>>()?;
                let raw = arguments.is_empty() && index.generic(name);
                Shown::Class(ShownClass {
                    name: name.clone(),
                    enclosing: None,
                    arguments,
                    raw,
                    declared: false,
                    marks: Vec::new(),
                })
            }
            Type::Variable(name) => Shown::Variable(name.clone(), Vec::new()),
            Type::Primitive(name) => Shown::Primitive(name.to_string(), Vec::new()),
            Type::Array(element) => Shown::Array(Box::new(self.model(element)?), Vec::new(), false),
            Type::Wildcard => Shown::Wildcard(None, Vec::new()),
            Type::Bounded(lower, bound) => Shown::Wildcard(Some((*lower, Box::new(self.model(bound)?))), Vec::new()),
            _ => return None,
        })
    }
}

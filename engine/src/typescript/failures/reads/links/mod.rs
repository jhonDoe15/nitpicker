//! Finds the function of the project that a call runs: in the same file, through imports, or as the method of a class.
mod asked;
mod outline;
mod stopping;

pub use asked::Asked;

use crate::typescript::failures::calls::Called;
use crate::typescript::failures::calls::view::{View, member_name, view};
use crate::typescript::failures::signs::logs::is_throwing;
use crate::typescript::resolve::{Modules, with_side_parsed};
use crate::typescript::support::nodes::Nodes;
use outline::{Outline, class_made};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    CallExpression, Class, ClassElement, Expression, MemberExpression, TSType, TSTypeAnnotation, TSTypeName,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::Span;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use stopping::{is_end, is_thrown_by_kit, refuses};

const MAX_PASSES: usize = 8;

/// A function of the project: its file, and its name or `Class.method`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Key {
    pub file: PathBuf,
    pub name: String,
}

#[derive(Default)]
pub struct Files {
    known: Mutex<HashMap<PathBuf, Option<Arc<Outline>>>>,
}

impl Files {
    pub fn outline(&self, file: &Path) -> Option<Arc<Outline>> {
        if let Some(known) = self.known.lock().expect("lock").get(file) {
            return known.clone();
        }
        let name = file.to_string_lossy().into_owned();
        let read = crate::engine::source::read_text(file).and_then(|text| {
            let read = || with_side_parsed(&name, &text, |parsed| Arc::new(Outline::of(parsed)));
            crate::engine::guard::file(super::COMMAND, &name, read).ok().flatten()
        });
        self.known
            .lock()
            .expect("lock")
            .insert(file.to_path_buf(), read.clone());
        read
    }

    /// Where the thing is declared that a file knows by this name.
    fn declared(&self, file: &Path, name: &str, passes: usize) -> Option<Key> {
        let outline = self.outline(file)?;
        if let Some(import) = outline.links.imports.get(name) {
            let target = Modules::shared().followed(&import.source, file)?;
            return self.exported(&target, &import.name, passes);
        }
        Some(Key {
            file: file.to_path_buf(),
            name: name.to_string(),
        })
    }

    fn exported(&self, file: &Path, name: &str, passes: usize) -> Option<Key> {
        let outline = self.outline(file).filter(|_| passes < MAX_PASSES)?;
        if let Some(local) = outline.links.exports.get(name) {
            return self.declared(file, local, passes + 1);
        }
        let followed = |source: &str| Modules::shared().followed(source, file);
        if let Some(passed) = outline.links.passed_on.get(name) {
            return self.exported(&followed(&passed.source)?, &passed.name, passes + 1);
        }
        let stars = outline.links.stars.iter().filter(|_| name != "default");
        stars
            .filter_map(|source| followed(source))
            .find_map(|target| self.exported(&target, name, passes + 1))
    }

    fn method(&self, class: &Key, method: &str) -> Option<Key> {
        let name = format!("{}.{method}", class.name);
        let is_known = self.outline(&class.file)?.functions.contains_key(&name);
        is_known.then(|| Key {
            file: class.file.clone(),
            name,
        })
    }

    /// The text of a function, to see what it says about files, random values and duplicates.
    pub fn text(&self, key: &Key) -> Option<(String, Arc<Outline>)> {
        let outline = self.outline(&key.file)?;
        let span = *outline.functions.get(&key.name)?;
        Some((span.source_text(&outline.text).to_string(), outline))
    }

    /// The name of the function that stands at this place of the file.
    pub fn name_at(&self, file: &Path, span: Span) -> Option<Key> {
        let outline = self.outline(file)?;
        let found = outline.functions.iter().find(|(_, at)| **at == span)?;
        Some(Key {
            file: file.to_path_buf(),
            name: found.0.clone(),
        })
    }
}

/// One file with its syntax tree, whose calls are followed.
pub struct Scope<'r, 'b> {
    pub files: &'r Files,
    pub nodes: &'r Nodes<'b>,
    pub file: &'r Path,
}

impl<'b> Scope<'_, 'b> {
    pub fn target(&self, callee: &'b Expression<'b>) -> Option<Key> {
        match view(callee) {
            View::Name(name) => self.function(self.nodes.symbol(name)?),
            View::Member(member) => self.member(member),
            _ => None,
        }
    }

    /// The call throws or ends the program, so nothing after it runs.
    pub fn stops(&self, call: &'b CallExpression<'b>) -> bool {
        let is_known = |key: Key| {
            self.files
                .outline(&key.file)
                .is_some_and(|file| file.stopping.contains(&key.name))
        };
        let is_plain = || {
            let View::Name(name) = view(&call.callee) else {
                return false;
            };
            let outline = self.files.outline(self.file);
            outline.is_some_and(|file| file.links.imports.get(name.name.as_str()).is_some_and(is_thrown_by_kit))
        };
        self.target(&call.callee).map_or_else(
            || is_end(call) || is_plain() || is_throwing(&Called::named(&call.callee).name),
            is_known,
        )
    }

    /// The function of the project throws when it is given nothing, or an empty list.
    pub fn refuses(&self, call: &'b CallExpression<'b>, is_list: bool) -> bool {
        self.target(&call.callee)
            .and_then(|key| self.files.text(&key))
            .is_some_and(|(text, _)| refuses(&text, is_list))
    }

    fn is_top_level(&self, symbol: SymbolId) -> bool {
        let scoping = self.nodes.semantic.scoping();
        scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
    }

    fn function(&self, symbol: SymbolId) -> Option<Key> {
        let name = self.nodes.semantic.scoping().symbol_name(symbol);
        if self.is_top_level(symbol) {
            let key = self.files.declared(self.file, name, 0)?;
            let is_known = self.files.outline(&key.file)?.functions.contains_key(&key.name);
            return is_known.then_some(key);
        }
        let span = match self.nodes.declaration(symbol) {
            AstKind::Function(function) => function.span,
            AstKind::VariableDeclarator(variable) => {
                let value = variable.init.as_ref()?.get_inner_expression();
                value.is_function().then(|| oxc_span::GetSpan::span(value))?
            }
            _ => return None,
        };
        Some(self.nested(span))
    }

    /// A function inside another one, which only this file can call.
    fn nested(&self, span: Span) -> Key {
        Key {
            file: self.file.to_path_buf(),
            name: format!("@{}", span.start),
        }
    }

    pub fn key_of(&self, function: NodeId) -> Key {
        let span = oxc_span::GetSpan::span(&self.nodes.semantic.nodes().kind(function));
        self.files.name_at(self.file, span).unwrap_or_else(|| self.nested(span))
    }

    fn member(&self, member: &'b MemberExpression<'b>) -> Option<Key> {
        let method = member_name(member)?;
        let class = match view(member.object()) {
            View::This => self.class_around(member)?.id.as_ref().map(|name| name.name.to_string()),
            View::Name(name) => {
                let symbol = self.nodes.symbol(name)?;
                if let Some(found) = self.of_module(symbol, method) {
                    return Some(found);
                }
                self.class_of(symbol)
            }
            View::Member(field) if matches!(view(field.object()), View::This) => {
                field_type(self.class_around(member)?, member_name(field)?)
            }
            _ => None,
        }?;
        self.files.method(&self.files.declared(self.file, &class, 0)?, method)
    }

    /// `store.find()` after `import * as store`, a static method, or the method of an object another file made.
    fn of_module(&self, symbol: SymbolId, method: &str) -> Option<Key> {
        if !self.is_top_level(symbol) {
            return None;
        }
        let name = self.nodes.semantic.scoping().symbol_name(symbol);
        let outline = self.files.outline(self.file)?;
        if let Some(import) = outline.links.imports.get(name).filter(|import| import.name == "*") {
            let target = Modules::shared().followed(&import.source, self.file)?;
            let key = self.files.exported(&target, method, 0)?;
            return self
                .files
                .outline(&key.file)?
                .functions
                .contains_key(&key.name)
                .then_some(key);
        }
        let key = self.files.declared(self.file, name, 0)?;
        let there = self.files.outline(&key.file)?;
        let class = match there.objects.get(&key.name) {
            Some(class) => self.files.declared(&key.file, class, 0)?,
            None => key,
        };
        self.files.method(&class, method)
    }

    fn class_of(&self, symbol: SymbolId) -> Option<String> {
        match self.nodes.declaration(symbol) {
            AstKind::VariableDeclarator(variable) => variable
                .init
                .as_ref()
                .and_then(class_made)
                .or_else(|| named(variable.type_annotation.as_deref())),
            AstKind::FormalParameter(parameter) => named(parameter.type_annotation.as_deref()),
            _ => None,
        }
    }

    fn class_around(&self, member: &MemberExpression) -> Option<&'b Class<'b>> {
        let id = match member {
            MemberExpression::StaticMemberExpression(member) => member.node_id.get(),
            MemberExpression::ComputedMemberExpression(member) => member.node_id.get(),
            MemberExpression::PrivateFieldExpression(member) => member.node_id.get(),
        };
        self.nodes
            .semantic
            .nodes()
            .ancestors(id)
            .find_map(|above| match above.kind() {
                AstKind::Class(class) => Some(class),
                _ => None,
            })
    }
}

fn named(annotation: Option<&TSTypeAnnotation>) -> Option<String> {
    let TSType::TSTypeReference(reference) = &annotation?.type_annotation else {
        return None;
    };
    match &reference.type_name {
        TSTypeName::IdentifierReference(name) => Some(name.name.to_string()),
        _ => None,
    }
}

/// The class that a field holds, from its type, its value or the constructor parameter that declares it.
fn field_type(class: &Class, field: &str) -> Option<String> {
    class.body.body.iter().find_map(|element| match element {
        ClassElement::PropertyDefinition(property) if property.key.is_specific_static_name(field) => {
            named(property.type_annotation.as_deref()).or_else(|| property.value.as_ref().and_then(class_made))
        }
        ClassElement::MethodDefinition(method) if method.kind.is_constructor() => {
            let own = method
                .value
                .params
                .items
                .iter()
                .filter(|each| each.accessibility.is_some() || each.readonly);
            let mut own = own.filter(|each| each.pattern.get_identifier_name().is_some_and(|name| name == field));
            own.find_map(|each| named(each.type_annotation.as_deref()))
        }
        _ => None,
    })
}

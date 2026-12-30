//! The definitions of a file as the rules over a whole project read them.
use super::links::Links;
use crate::project::facts;
use crate::typescript::strings::Halves;
use crate::typescript::structure::reuse::Form;
use crate::typescript::structure::reuse::definitions::{Binding, Definition, hash};
use crate::typescript::structure::reuse::modules::{Exports, is_entry_name};

/// The file a definition is in, and what it needs of it.
pub struct Home<'h> {
    pub path: &'h str,
    pub halves: Halves,
    pub exports: &'h Exports,
    pub links: &'h Links,
}

/// A definition of a file that is compared with this project, which has no key and no exports: nobody asks for them.
pub fn plain(definition: Definition, form: Form) -> facts::Definition {
    let is_compared = form == Form::Compared;
    facts::Definition {
        name: definition.name,
        kind: definition.kind.into(),
        line: definition.line as usize,
        lines: Some(definition.lines as usize),
        tokens: definition.tokens,
        untyped_tokens: is_compared.then_some(definition.untyped_tokens),
        text: is_compared.then_some(definition.text),
        size: Some(definition.size),
        literal: definition.literal,
        used_locally: definition.used_locally,
        ..facts::Definition::default()
    }
}

impl Home<'_> {
    /// A digest of the code with what its own file says about the names it reads, then where the imported ones lead.
    fn key(&self, definition: &Definition) -> String {
        let mut read = Vec::new();
        let mut imported = Vec::new();
        for free in &definition.free {
            let name = &free.name;
            match &free.binding {
                Binding::Local { text } => read.push(format!("{name}={text}")),
                Binding::Import {
                    specifier,
                    imported: member,
                } => {
                    read.push(format!("{name}="));
                    imported.push(format!("{name}={}#{member}", self.links.source(specifier, self.path)));
                }
            }
        }
        let digest = hash(self.halves, &format!("{}|{}", definition.text, read.join(",")));
        hash(self.halves, &format!("{digest}|{}", imported.join(",")))
    }

    pub fn definition(&self, definition: Definition, form: Form) -> facts::Definition {
        let export_names = self.exports.names_of(&definition);
        facts::Definition {
            key: Some(self.key(&definition)),
            entry: export_names.iter().any(|name| is_entry_name(name)),
            exported: !export_names.is_empty(),
            export_names: Some(export_names),
            ..plain(definition, form)
        }
    }
}

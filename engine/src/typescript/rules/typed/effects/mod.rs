//! Questions of the effects analysis: what a name resolves to through aliases and shorthand properties, the
//! declaration of a value's type, what kind of file a declaration is in, and whether a call's value is awaitable.
pub mod store;

use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::type_flags;
use serde::Deserialize;
use serde_json::json;
use std::rc::Rc;

#[derive(Deserialize, Default, Clone, Copy)]
pub struct FileOrigin {
    #[serde(default, rename = "isDefaultLibrary")]
    pub default_library: bool,
    #[serde(default, rename = "isFromExternalLibrary")]
    pub external_library: bool,
}

impl Types {
    /// `getSymbolAtLocation`; an index signature access answers no symbol, as in TypeScript 6.
    pub fn symbol_at_handle(&mut self, handle: &str) -> Option<Rc<Symbol>> {
        let found = self.session.symbol_at(handle);
        self.answered(found.map(Some))
            .flatten()
            .filter(|symbol| symbol.name != "__index")
    }

    /// `getAliasedSymbol` when the symbol is an alias.
    pub fn unaliased(&mut self, symbol: Option<Rc<Symbol>>) -> Option<Rc<Symbol>> {
        let found = self.session.resolved(symbol);
        self.answered(found.map(Some)).flatten()
    }

    /// `getShorthandAssignmentValueSymbol` of a shorthand property assignment.
    pub fn shorthand_value_symbol(&mut self, handle: &str) -> Option<Rc<Symbol>> {
        let found: Result<Option<Symbol>, String> = self
            .session
            .ask("getShorthandAssignmentValueSymbol", json!({ "location": handle }));
        self.answered(found).map(Rc::new)
    }

    /// `(type.aliasSymbol ?? type.getSymbol())?.declarations?.[0]` of the non-nullable type at the node.
    pub fn type_declaration(&mut self, handle: &str) -> Option<String> {
        let kind = self.type_at_handle(handle)?;
        let kind = self.non_nullable(&kind)?;
        let symbol = if kind.alias_symbol.is_some() {
            let found: Result<Option<Symbol>, String> =
                self.session.ask("getAliasSymbolOfType", json!({ "objectId": kind.id }));
            self.answered(found).map(Rc::new)
        } else {
            self.symbol(&kind)
        };
        symbol?.declarations.first().cloned()
    }

    /// Whether the file is a default library file and whether it was loaded as an external library.
    pub fn file_origin(&mut self, path: &str) -> FileOrigin {
        let key = format!("origin:{path}");
        if let Some(known) = self.kept.get(&key) {
            let external = self.kept.get(&format!("external:{path}")).copied().unwrap_or_default();
            return FileOrigin {
                default_library: *known,
                external_library: external,
            };
        }
        let found: Result<Option<FileOrigin>, String> =
            self.session.ask("getSourceFileMetadata", json!({ "file": path }));
        let found = self.answered(found).unwrap_or_default();
        if self.refused.is_none() {
            self.kept.insert(key, found.default_library);
            self.kept.insert(format!("external:{path}"), found.external_library);
        }
        found
    }

    /// Fills the kept answers of `file_origin` for many files with one request.
    pub fn file_origins_ahead(&mut self, paths: &[String]) {
        let missing: Vec<&String> = paths
            .iter()
            .filter(|path| !self.kept.contains_key(&format!("origin:{path}")))
            .collect();
        let questions = missing.iter().map(|path| json!({ "file": path })).collect();
        let found: Result<Vec<Option<FileOrigin>>, String> = self.session.ask_many("getSourceFileMetadata", questions);
        let found = self.answered(found);
        if self.refused.is_some() {
            return;
        }
        for (path, origin) in missing.into_iter().zip(found) {
            let origin = origin.unwrap_or_default();
            self.kept.insert(format!("origin:{path}"), origin.default_library);
            self.kept.insert(format!("external:{path}"), origin.external_library);
        }
    }

    /// `isAsyncCall` without its callback test: the call's type is `any`, or some member of it has a `then`
    /// that can be called.
    pub fn is_awaitable_call(&mut self, call: &str) -> bool {
        let Some(kind) = self.type_at_handle(call) else {
            return false;
        };
        if kind.flags & type_flags::ANY != 0 {
            return true;
        }
        let parts = if kind.flags & type_flags::UNION != 0 {
            self.parts(&kind).to_vec()
        } else {
            vec![kind]
        };
        for part in parts {
            let Some(apparent) = self.apparent(&part) else { continue };
            let Some(then) = self.property(&apparent, "then") else {
                continue;
            };
            let found = self
                .session
                .server
                .type_of_symbol_at(&self.session.project, then.id, call);
            let Some(callable) = self.answered(found) else { continue };
            if self.signature_count(&callable, false) > 0 {
                return true;
            }
        }
        false
    }

    /// The declarations of a property of the type at the node: `getPropertyOfType(getTypeAtLocation(node), name)`.
    pub fn property_declarations(&mut self, handle: &str, name: &str) -> Vec<String> {
        let Some(kind) = self.type_at_handle(handle) else {
            return Vec::new();
        };
        self.property(&kind, name)
            .map_or_default(|symbol| symbol.declarations.clone())
    }

    /// The files of the program, in the compiler's order.
    pub fn program_files(&mut self) -> Vec<String> {
        self.asks_types();
        self.session.files.clone()
    }
}

//! What the types and declarations of the project say about emitters: classes that extend one, and helpers of the
//! project that take care of an emitter they are given.
mod helper_bodies;

use super::emitter_modules::is_emitter_type;
use crate::typescript::rules::effects::packages::package_from_path;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::object_flags;

const MAX_BASES: usize = 32;
const TYPESCRIPT_FILES: [&str; 4] = [".ts", ".tsx", ".mts", ".cts"];

impl Types {
    fn is_emitter_class(&mut self, kind: &Type) -> bool {
        let Some(symbol) = self.symbol(kind) else { return false };
        let file = symbol
            .declarations
            .first()
            .and_then(|declaration| parse_handle(declaration))
            .map(|(_, _, path)| path);
        file.and_then(package_from_path)
            .is_some_and(|module| is_emitter_type(&module, &symbol.name))
    }

    /// `isTypedEmitter`: whether a class made by `new` is, or extends, an emitter class of a known module.
    pub fn is_emitter_instance(&mut self, creation: Node) -> bool {
        if !TYPESCRIPT_FILES.iter().any(|ending| self.file().ends_with(ending)) {
            return false;
        }
        let mut pending: Vec<Type> = self.type_at(creation.start(), creation.end()).into_iter().collect();
        let mut index = 0;
        while index < pending.len().min(MAX_BASES) {
            let kind = self.target(&pending[index]).unwrap_or_else(|| pending[index].clone());
            index += 1;
            if self.is_emitter_class(&kind) {
                return true;
            }
            if kind.object_flags & object_flags::CLASS_OR_INTERFACE != 0 {
                let known: Vec<u64> = pending.iter().map(|known| known.id).collect();
                pending.extend(
                    self.base_types(&kind)
                        .into_iter()
                        .filter(|base| !known.contains(&base.id)),
                );
            }
        }
        false
    }
}

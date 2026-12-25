//! Whether a parameter symbol is declared with a question mark or an initializer.
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind;

impl Types {
    /// The symbol's value declaration is a parameter with a `?` or an initializer.
    pub fn is_declared_optional(&mut self, symbol: &Symbol) -> bool {
        let Some(declaration) = symbol.value_declaration.as_deref() else {
            return false;
        };
        let Some((index, _, path)) = parse_handle(declaration) else {
            return false;
        };
        let table = self.session.table(path);
        let Some(table) = self.answered(table.map(Some)) else {
            return false;
        };
        table.kind(index) == kind::PARAMETER
            && (table.child(index, "questionToken").is_some() || table.child(index, "initializer").is_some())
    }
}

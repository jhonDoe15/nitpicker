//! A field read from a request object, such as `dto.name`: whether its declaration already trims it.
use crate::typescript::rules::request_inputs::tree::{Tree, is_pa};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::tables::{kind, type_flags};

/// `/^(?:Trim|Strip)\w*$/u` of the decorator without its arguments, or a call in it that trims.
fn is_trimming(decorator: &str) -> bool {
    let name = decorator.trim_start_matches('@').split('(').next().unwrap_or_default();
    let word = name
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_');
    (word && (name.starts_with("Trim") || name.starts_with("Strip"))) || super::bindings::trims(decorator)
}

impl Types {
    /// `fieldIsTrimmed`: whether a decorator of the declaration trims the text.
    fn is_trimmed_at_declaration(&mut self, declaration: &str) -> bool {
        let Some((index, _, path)) = parse_handle(declaration) else {
            return true;
        };
        let Some(table) = self.table_of(path) else { return true };
        let decorators = table
            .listed(index, "modifiers")
            .into_iter()
            .filter(|modifier| table.kind(*modifier) == kind::DECORATOR);
        decorators
            .into_iter()
            .any(|decorator| is_trimming(table.node_text(decorator)))
    }

    /// Whether a property is text that its declaration leaves as the request sent it.
    fn is_untrimmed_text(&mut self, access: Node, name: Node) -> bool {
        let found = self
            .type_at(access.start(), access.end())
            .and_then(|kind| self.non_nullable(&kind));
        if !found.is_some_and(|kind| kind.flags & type_flags::STRING_LIKE != 0) {
            return false;
        }
        let handle = self.handle_at(Some(kind::IDENTIFIER), name.start(), name.end());
        let symbol = handle.and_then(|handle| self.symbol_named(&handle, false));
        symbol
            .and_then(|symbol| symbol.declarations.first().cloned())
            .is_some_and(|declaration| !self.is_trimmed_at_declaration(&declaration))
    }
}

/// The name of the field a node reads from the object `name`, when it is untrimmed text.
pub fn untrimmed_field(tree: &Tree, node: Node, name: &str) -> Option<String> {
    let object = node
        .node("object")
        .filter(|object| is_pa(node) && object.is("Identifier"))?;
    let property = node
        .node("property")
        .filter(|property| object.name().as_deref() == Some(name) && property.is("Identifier"))?;
    tree.ask(|types| types.is_untrimmed_text(node, property))
        .then(|| property.name().map(std::borrow::Cow::into_owned))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::is_trimming;

    #[test]
    fn a_decorator_that_trims_is_known_by_its_name_or_its_code() {
        assert!(is_trimming("@Trim()"));
        assert!(is_trimming("@Transform(({ value }) => value.trim())"));
        assert!(!is_trimming("@Transform(({ value }) => value.toLowerCase())"));
        assert!(!is_trimming("@IsString()"));
    }
}

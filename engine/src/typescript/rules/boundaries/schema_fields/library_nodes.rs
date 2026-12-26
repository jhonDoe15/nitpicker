//! `library-nodes`: which schema library a name, member or call comes from, and the export it names.
use super::forms::{SCHEMA_LIBRARIES, SchemaLibrary};
use crate::typescript::rules::boundaries::schema_receivers::Receivers;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::time_zones::bindings::{is_from_packages, of_definition};
use std::borrow::Cow;

pub struct Binding {
    pub library: &'static SchemaLibrary,
    pub name: Option<String>,
}

pub struct Export {
    pub library: &'static SchemaLibrary,
    pub name: String,
}

/// `propertyName`: the identifier after the dot of a plain member access.
pub fn property_name(member: Node) -> Option<String> {
    if !member.is("MemberExpression") || member.flag("computed") {
        return None;
    }
    member
        .node("property")
        .filter(|property| property.is("Identifier"))
        .and_then(|property| property.name())
        .map(Cow::into_owned)
}

fn is_namespace_binding(binding: &Binding) -> bool {
    binding
        .name
        .as_ref()
        .is_none_or(|name| binding.library.forms.namespaces.contains(&name.as_str()))
}

/// `chainBase`: the start of a chain of calls and member accesses.
pub fn chain_base(mut node: Node) -> Node {
    loop {
        let next = match node.kind() {
            "CallExpression" => node.node("callee"),
            "MemberExpression" => node.node("object"),
            _ => None,
        };
        match next {
            Some(next) => node = next,
            None => return node,
        }
    }
}

impl<'v> Receivers<'_, 'v, '_> {
    pub fn schema_binding(&self, identifier: Node<'v>) -> Option<Binding> {
        let defs = self.defs(identifier);
        for library in &SCHEMA_LIBRARIES {
            let found = defs
                .iter()
                .flatten()
                .filter_map(of_definition)
                .find(|binding| is_from_packages(&binding.source, library.packages));
            if let Some(found) = found {
                return Some(Binding {
                    library,
                    name: found.name,
                });
            }
        }
        let name = identifier.name()?;
        let global = SCHEMA_LIBRARIES
            .iter()
            .find(|library| library.forms.globals.contains(&name.as_ref()))?;
        let declared = defs.is_some_and(|defs| !defs.is_empty());
        (!declared).then_some(Binding {
            library: global,
            name: None,
        })
    }

    fn namespace_of(&self, node: Node<'v>) -> Option<&'static SchemaLibrary> {
        if node.is("Identifier") {
            return self
                .schema_binding(node)
                .filter(is_namespace_binding)
                .map(|binding| binding.library);
        }
        let name = property_name(node)?;
        let object = node.node("object").filter(|object| object.is("Identifier"))?;
        let binding = self.schema_binding(object)?;
        (binding.name.is_none() && binding.library.forms.namespaces.contains(&name.as_str())).then_some(binding.library)
    }

    /// `exportOf`: the library and the name a member access or imported name stands for.
    pub fn export_of(&self, node: Node<'v>) -> Option<Export> {
        if node.is("MemberExpression") {
            let name = property_name(node)?;
            return self
                .namespace_of(node.node("object")?)
                .map(|library| Export { library, name });
        }
        if !node.is("Identifier") {
            return None;
        }
        let binding = self
            .schema_binding(node)
            .filter(|binding| !is_namespace_binding(binding))?;
        Some(Export {
            library: binding.library,
            name: binding.name?,
        })
    }

    pub fn called_export(&self, node: Node<'v>) -> Option<Export> {
        node.node("callee")
            .filter(|_| node.is("CallExpression"))
            .and_then(|callee| self.export_of(callee))
    }

    pub fn chain_library(&self, node: Node<'v>) -> Option<&'static SchemaLibrary> {
        let base = chain_base(node);
        base.is("Identifier")
            .then(|| self.schema_binding(base).map(|binding| binding.library))
            .flatten()
    }
}

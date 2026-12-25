//! `hasUniqueKeys`: the loop walks a `const` list that cannot repeat a key: `Object.keys(...)`, or the spread or
//! `Array.from` of a `Set`, a `Map` or its `keys()`.
use crate::typescript::rules::config_lookups::env_reads::const_definition;
use crate::typescript::rules::io_loops::batch::Ask;
use crate::typescript::rules::support::view::Node;

const UNIQUE_TYPES: [&str; 2] = ["Set", "Map"];

fn is_named(node: Option<Node>, owner: &str, method: &str) -> bool {
    node.is_some_and(|node| {
        node.is("MemberExpression")
            && node
                .node("object")
                .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some(owner))
            && node
                .node("property")
                .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some(method))
    })
}

impl Ask<'_, '_, '_> {
    fn has_type_named(&self, node: Node) -> bool {
        let mut types = self.types.borrow_mut();
        let Some(found) = types.type_at(node.start(), node.end()) else {
            return false;
        };
        types
            .symbol(&found)
            .is_some_and(|symbol| UNIQUE_TYPES.contains(&symbol.name.as_str()))
    }

    fn is_unique_keys(&self, node: Node) -> bool {
        match node.kind() {
            "NewExpression" => node.node("callee").is_some_and(|callee| {
                callee.is("Identifier") && callee.name().is_some_and(|name| UNIQUE_TYPES.contains(&name.as_ref()))
            }),
            "Identifier" => self.has_type_named(node),
            "CallExpression" => {
                let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"));
                let keys = callee
                    .and_then(|callee| callee.node("property"))
                    .is_some_and(|property| property.is("Identifier") && property.name().as_deref() == Some("keys"));
                keys && callee
                    .and_then(|callee| callee.node("object"))
                    .is_some_and(|object| self.has_type_named(object))
            }
            _ => false,
        }
    }

    fn is_unique_list(&self, node: Option<Node>) -> bool {
        let Some(node) = node else { return false };
        if node.is("ArrayExpression") {
            let elements = node.list("elements");
            let only = elements
                .first()
                .copied()
                .flatten()
                .filter(|only| elements.len() == 1 && only.is("SpreadElement"));
            return only
                .and_then(|only| only.node("argument"))
                .is_some_and(|argument| self.is_unique_keys(argument));
        }
        if !node.is("CallExpression") {
            return false;
        }
        if is_named(node.node("callee"), "Object", "keys") {
            return true;
        }
        let arguments = node.list("arguments");
        let argument = arguments.first().copied().flatten().filter(|_| arguments.len() == 1);
        is_named(node.node("callee"), "Array", "from") && argument.is_some_and(|argument| self.is_unique_keys(argument))
    }

    /// `hasUniqueKeys`.
    pub fn has_unique_keys(&self, iterable: Node) -> bool {
        if !iterable.is("Identifier") {
            return false;
        }
        const_definition(self.scopes, iterable)
            .is_some_and(|definition| self.is_unique_list(definition.node.node("init")))
    }
}

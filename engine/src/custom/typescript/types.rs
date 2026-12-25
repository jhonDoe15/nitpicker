//! `type` and `subtypeOf` for TypeScript rules: the compiler's type of the node, by the name of the type, in the
//! typed pass. A union matches when each of its members does, an intersection when one of them does, and `null`
//! and `undefined` are left out of the type unless the rule names them.
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::object_flags as objects;
use crate::typescript::types::tables::type_flags as flags;

/// The primitive names, the flag of the type, and the flags of the literal types that are subtypes of it.
const PRIMITIVES: &[(&str, u32, u32)] = &[
    (
        "string",
        flags::STRING,
        flags::STRING_LITERAL | flags::TEMPLATE_LITERAL | flags::STRING_MAPPING,
    ),
    ("number", flags::NUMBER, flags::NUMBER_LITERAL),
    ("bigint", flags::BIG_INT, flags::BIG_INT_LITERAL),
    ("boolean", flags::BOOLEAN, flags::BOOLEAN_LITERAL),
    ("symbol", flags::ES_SYMBOL, flags::UNIQUE_ES_SYMBOL),
    ("any", flags::ANY, 0),
    ("unknown", flags::UNKNOWN, 0),
    ("never", flags::NEVER, 0),
    ("void", flags::VOID, 0),
    ("null", flags::NULL, 0),
    ("undefined", flags::UNDEFINED, 0),
    ("object", flags::NON_PRIMITIVE, 0),
];

/// How many classes and interfaces up `subtypeOf` looks.
const DEPTH: usize = 16;

pub fn matches(types: &std::cell::RefCell<Types>, node: Node, name: &str, exact: bool) -> bool {
    let mut types = types.borrow_mut();
    let Some(found) = types.type_at(node.start(), named_end(node)) else {
        return false;
    };
    let kept = matches!(name, "null" | "undefined") || found.flags & flags::ANY_OR_UNKNOWN != 0;
    let found = if kept {
        found
    } else {
        types.non_nullable(&found).unwrap_or(found)
    };
    Wanted { name, exact }.whole(&mut types, &found, 0)
}

/// Where the node ends for the compiler: a declared name's ESTree range takes in its `?` and type annotation, which
/// the compiler's identifier does not.
fn named_end(node: Node) -> u32 {
    let annotated = !matches!(node.get("typeAnnotation"), Value::Null) || node.flag("optional");
    match node.name() {
        Some(name) if node.is("Identifier") && annotated => node.start() + name.len() as u32,
        _ => node.end(),
    }
}

struct Wanted<'n> {
    name: &'n str,
    exact: bool,
}

impl Wanted<'_> {
    fn whole(&self, types: &mut Types, kind: &Type, depth: usize) -> bool {
        let primitive = self.primitive();
        if primitive.is_some_and(|wanted| kind.flags & wanted != 0) {
            return true;
        }
        if kind.flags & flags::UNION != 0 {
            let parts = types.parts(kind);
            return !parts.is_empty() && parts.iter().all(|part| self.whole(types, part, depth));
        }
        if kind.flags & flags::INTERSECTION != 0 {
            return types.parts(kind).iter().any(|part| self.whole(types, part, depth));
        }
        if kind.flags & flags::TYPE_PARAMETER != 0 {
            return !self.exact
                && depth < DEPTH
                && types
                    .base_constraint(kind)
                    .is_some_and(|constraint| self.whole(types, &constraint, depth + 1));
        }
        primitive.is_none() && self.object(types, kind, depth)
    }

    /// The flags a type has when it matches the primitive name, when the name is one.
    fn primitive(&self) -> Option<u32> {
        let (_, flag, literals) = PRIMITIVES.iter().find(|(primitive, _, _)| *primitive == self.name)?;
        Some(if self.exact { *flag } else { flag | literals })
    }

    fn object(&self, types: &mut Types, kind: &Type, depth: usize) -> bool {
        let declared = objects::CLASS | objects::INTERFACE | objects::REFERENCE;
        if kind.flags & flags::OBJECT == 0 || kind.object_flags & declared == 0 || kind.symbol.is_none() {
            return false;
        }
        if types.symbol(kind).is_some_and(|symbol| symbol.name == self.name) {
            return true;
        }
        if self.exact || depth >= DEPTH {
            return false;
        }
        let declared = types.target(kind).unwrap_or_else(|| kind.clone());
        types
            .base_types(&declared)
            .iter()
            .any(|base| self.object(types, base, depth + 1))
    }
}

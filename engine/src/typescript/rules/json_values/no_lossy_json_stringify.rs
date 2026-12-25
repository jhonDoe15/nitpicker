//! `no-lossy-json-stringify`: `JSON.stringify` of a value whose type holds a bigint, Map, Set or RegExp, with no
//! replacer. The type is walked three levels deep through unions, list elements, properties and index signatures;
//! a type with `toJSON` is trusted.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::type_flags;
use std::collections::HashSet;

const RULE: &str = "no-lossy-json-stringify";
const LOSSY_CLASSES: [&str; 7] = [
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "RegExp",
    "ReadonlyMap",
    "ReadonlySet",
];
const MAX_DEPTH: usize = 3;
const MAX_PROPERTIES: usize = 30;

fn message(kind: &str) -> String {
    format!(
        "JSON.stringify gets a value whose type holds a {kind}: a bigint throws, and a Map, Set or RegExp becomes `{{}}`. Convert before the call (`String(id)`, `[...map]`, `Object.fromEntries(map)`), add `toJSON`, or pass a replacer."
    )
}

fn is_json_stringify(callee: Node) -> bool {
    let named = |field: &str, name: &str| {
        callee
            .node(field)
            .is_some_and(|node| node.name().as_deref() == Some(name))
    };
    callee.is("MemberExpression")
        && !callee.flag("computed")
        && named("object", "JSON")
        && named("property", "stringify")
}

fn has_replacer(arguments: &[Node]) -> bool {
    let Some(replacer) = arguments.get(1) else { return false };
    !(replacer.is_null_value() || replacer.name().as_deref() == Some("undefined"))
}

struct Walk<'t> {
    types: &'t mut Types,
    at: (u32, u32),
}

impl Walk<'_> {
    fn symbol_name(&mut self, kind: &Type) -> Option<String> {
        self.types.symbol(kind).map(|symbol| symbol.name.clone())
    }

    fn element_types(&mut self, kind: &Type) -> Vec<Type> {
        let name = self.symbol_name(kind);
        let list = matches!(name.as_deref(), Some("Array" | "ReadonlyArray")) || self.types.is_tuple_type(kind);
        if list && Types::is_reference(kind) {
            self.types.type_arguments(kind)
        } else {
            Vec::new()
        }
    }

    fn member_types(&mut self, kind: &Type) -> Vec<Type> {
        let properties = self.types.properties(kind);
        if properties.len() > MAX_PROPERTIES {
            return Vec::new();
        }
        let (start, end) = self.at;
        let mut found: Vec<Type> = Vec::new();
        for property in &properties {
            match self.types.symbol_type_at(property, start, end) {
                Some(kind) => found.push(kind),
                None => self.types.refuse("no type for a property of a stringified value"),
            }
        }
        found.extend(self.types.index_value_types(kind));
        found
    }

    fn direct_name(&mut self, kind: &Type) -> Option<String> {
        if kind.flags & (type_flags::BIG_INT | type_flags::BIG_INT_LITERAL) != 0 {
            return Some("bigint".to_string());
        }
        if kind.flags & type_flags::OBJECT == 0 {
            return None;
        }
        self.symbol_name(kind)
            .filter(|name| LOSSY_CLASSES.contains(&name.as_str()))
    }

    fn children(&mut self, kind: &Type, depth: usize) -> Vec<(Type, usize)> {
        if kind.flags & type_flags::UNION_OR_INTERSECTION != 0 {
            return self
                .types
                .parts(kind)
                .iter()
                .map(|part| (part.clone(), depth))
                .collect();
        }
        if kind.flags & type_flags::OBJECT == 0 || self.types.property(kind, "toJSON").is_some() {
            return Vec::new();
        }
        let mut parts = self.element_types(kind);
        parts.extend(self.member_types(kind));
        parts.into_iter().map(|part| (part, depth + 1)).collect()
    }

    fn lossy(&mut self, kind: Type) -> Option<String> {
        let mut seen = HashSet::new();
        let mut pending = vec![(kind, 0)];
        while let Some((kind, depth)) = pending.pop() {
            if depth > MAX_DEPTH || !seen.insert(kind.id) {
                continue;
            }
            if let Some(name) = self.direct_name(&kind) {
                return Some(name);
            }
            let mut children = self.children(&kind, depth);
            children.reverse();
            pending.extend(children);
        }
        None
    }
}

pub fn check(context: &mut Context) {
    let (Some((view, _)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let arguments = call.nodes("arguments");
        let Some(value) = arguments.first().copied() else {
            continue;
        };
        if !call.node("callee").is_some_and(is_json_stringify) || has_replacer(&arguments) || value.is("SpreadElement")
        {
            continue;
        }
        let mut types = types.borrow_mut();
        let kind = types.type_at(value.start(), value.end());
        let lossy = match kind {
            Some(kind) => Walk {
                types: &mut types,
                at: (value.start(), value.end()),
            }
            .lossy(kind),
            None => {
                types.refuse("no type for a stringified value");
                None
            }
        };
        if types.refused.is_some() {
            return;
        }
        if let Some(kind) = lossy {
            found.push((call.start(), call.end(), message(&kind)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
